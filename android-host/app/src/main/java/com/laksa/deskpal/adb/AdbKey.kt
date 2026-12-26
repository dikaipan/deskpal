package com.laksa.deskpal.adb

import android.content.Context
import android.util.Base64
import java.io.ByteArrayOutputStream
import java.io.File
import java.math.BigInteger
import java.security.KeyFactory
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.PrivateKey
import java.security.Signature
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import java.security.interfaces.RSAPublicKey
import java.security.spec.PKCS8EncodedKeySpec
import java.security.spec.X509EncodedKeySpec
import java.util.Date

/**
 * The RSA identity this app uses towards its own phone's adbd: the key adbd is told about during
 * pairing (in Android's "adb public key" encoding) and the self-signed certificate presented in
 * the TLS handshake (adbd only checks that the certificate's key is a paired key).
 */
class AdbKey private constructor(private val keyPair: KeyPair) {

    val privateKey: PrivateKey get() = keyPair.private

    val certificate: X509Certificate by lazy {
        val der = buildCertificate(keyPair)
        CertificateFactory.getInstance("X.509").generateCertificate(der.inputStream()) as X509Certificate
    }

    /** "<base64 of android RSAPublicKey struct> <label>\0", the payload of the pairing PeerInfo. */
    fun pairingPeerInfoData(label: String): ByteArray =
        (Base64.encodeToString(androidPublicKey(keyPair.public as RSAPublicKey), Base64.NO_WRAP) + " " + label)
            .toByteArray(Charsets.UTF_8) + 0

    companion object {
        private const val FILE = "adb_key.pk8"
        private const val KEY_BITS = 2048

        fun loadOrCreate(context: Context): AdbKey {
            val file = File(context.noBackupFilesDir, FILE)
            if (file.exists()) {
                runCatching {
                    val factory = KeyFactory.getInstance("RSA")
                    val private = factory.generatePrivate(PKCS8EncodedKeySpec(file.readBytes()))
                    val crt = private as java.security.interfaces.RSAPrivateCrtKey
                    val public = factory.generatePublic(java.security.spec.RSAPublicKeySpec(crt.modulus, crt.publicExponent))
                    return AdbKey(KeyPair(public, private))
                }
            }
            val pair = KeyPairGenerator.getInstance("RSA").apply { initialize(KEY_BITS) }.generateKeyPair()
            file.writeBytes(pair.private.encoded)
            return AdbKey(pair)
        }

        /** Android's `RSAPublicKey` struct (libcrypto_utils android_pubkey): 524 bytes. */
        internal fun androidPublicKey(key: RSAPublicKey): ByteArray {
            val words = KEY_BITS / 32
            val n = key.modulus
            val two32 = BigInteger.ONE.shiftLeft(32)
            val n0inv = n.mod(two32).modInverse(two32).negate().mod(two32)
            val rr = BigInteger.ONE.shiftLeft(KEY_BITS * 2).mod(n)
            val out = ByteArrayOutputStream()
            fun le32(v: Long) = repeat(4) { out.write(((v ushr (8 * it)) and 0xff).toInt()) }
            fun leBig(v: BigInteger) {
                val be = v.toByteArray()
                val le = ByteArray(KEY_BITS / 8)
                for (i in le.indices) le[i] = if (i < be.size) be[be.size - 1 - i] else 0
                out.write(le)
            }
            le32(words.toLong())
            le32(n0inv.toLong())
            leBig(n)
            leBig(rr)
            le32(key.publicExponent.toLong())
            return out.toByteArray()
        }

        // ---- minimal DER writer for a self-signed X.509 v3 certificate ----

        private fun der(tag: Int, body: ByteArray): ByteArray {
            val out = ByteArrayOutputStream()
            out.write(tag)
            when {
                body.size < 0x80 -> out.write(body.size)
                body.size < 0x100 -> { out.write(0x81); out.write(body.size) }
                else -> { out.write(0x82); out.write(body.size ushr 8); out.write(body.size and 0xff) }
            }
            out.write(body)
            return out.toByteArray()
        }

        private fun seq(vararg parts: ByteArray) = der(0x30, parts.fold(ByteArray(0)) { a, b -> a + b })

        private fun oid(vararg bytes: Int) = der(0x06, ByteArray(bytes.size) { bytes[it].toByte() })

        private fun utcTime(date: Date): ByteArray {
            val fmt = java.text.SimpleDateFormat("yyMMddHHmmss'Z'", java.util.Locale.US)
            fmt.timeZone = java.util.TimeZone.getTimeZone("UTC")
            return der(0x17, fmt.format(date).toByteArray(Charsets.US_ASCII))
        }

        private fun buildCertificate(pair: KeyPair): ByteArray {
            val sha256WithRsa = seq(oid(0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b), der(0x05, ByteArray(0)))
            val name = seq(der(0x31, seq(oid(0x55, 0x04, 0x03), der(0x0c, "adb".toByteArray()))))
            val now = System.currentTimeMillis()
            val validity = seq(utcTime(Date(now - 86_400_000L)), utcTime(Date(now + 20L * 365 * 86_400_000L)))
            val tbs = seq(
                der(0xa0, der(0x02, byteArrayOf(2))),                 // version v3
                der(0x02, byteArrayOf(1)),                             // serial
                sha256WithRsa,
                name,
                validity,
                name,
                pair.public.encoded,                                   // SubjectPublicKeyInfo
            )
            val signature = Signature.getInstance("SHA256withRSA").run {
                initSign(pair.private)
                update(tbs)
                sign()
            }
            return seq(tbs, sha256WithRsa, der(0x03, byteArrayOf(0) + signature))
        }
    }
}
