package com.laksa.deskpal.link.security

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Log
import java.math.BigInteger
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.MessageDigest
import java.security.PrivateKey
import java.security.cert.X509Certificate
import java.security.spec.ECGenParameterSpec
import java.util.Date
import javax.security.auth.x500.X500Principal

/**
 * The phone's Deskpal Link identity (ADR-009): an EC P-256 key that never leaves Android Keystore,
 * with the self-signed certificate Keystore issues for it. The SHA-256 of that certificate is what
 * laptops pin.
 */
object LinkIdentity {
    private const val TAG = "DeskpalLinkIdentity"
    private const val KEYSTORE = "AndroidKeyStore"
    const val ALIAS = "deskpal_link_identity"

    class Identity(val privateKey: PrivateKey, val certificate: X509Certificate) {
        val fingerprint: ByteArray = sha256(certificate.encoded)
        val fingerprintHex: String = fingerprint.toHex()
    }

    @Volatile private var cached: Identity? = null

    @Synchronized
    fun get(): Identity {
        cached?.let { return it }
        val ks = KeyStore.getInstance(KEYSTORE).apply { load(null) }
        if (!ks.containsAlias(ALIAS)) generate()
        val entry = ks.getEntry(ALIAS, null) as KeyStore.PrivateKeyEntry
        return Identity(entry.privateKey, entry.certificate as X509Certificate).also {
            cached = it
            Log.i(TAG, "identity ${it.fingerprintHex.take(16)}…")
        }
    }

    private fun generate() {
        val spec = KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_SIGN)
            .setAlgorithmParameterSpec(ECGenParameterSpec("secp256r1"))
            // NONE: TLS stacks sign pre-hashed data with Keystore keys.
            .setDigests(KeyProperties.DIGEST_NONE, KeyProperties.DIGEST_SHA256, KeyProperties.DIGEST_SHA384, KeyProperties.DIGEST_SHA512)
            .setCertificateSubject(X500Principal("CN=Deskpal Link host"))
            .setCertificateSerialNumber(BigInteger(64, java.security.SecureRandom()).abs().add(BigInteger.ONE))
            // Validity is not checked by either side (pinning by fingerprint); keep it wide.
            .setCertificateNotBefore(Date(0))
            .setCertificateNotAfter(Date(4102444800000L)) // 2100-01-01
            .build()
        KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, KEYSTORE).apply { initialize(spec) }.generateKeyPair()
        Log.i(TAG, "generated new identity key")
    }

    fun sha256(vararg parts: ByteArray): ByteArray =
        MessageDigest.getInstance("SHA-256").run {
            parts.forEach { update(it) }
            digest()
        }
}

fun ByteArray.toHex(): String = joinToString("") { "%02x".format(it) }

/** "ab12 cd34 …" groups for showing a fingerprint to people. */
fun String.groupedHex(groups: Int = 4): String = chunked(4).take(groups).joinToString(" ")
