package com.laksa.deskpal.adb

import android.net.ssl.SSLSockets
import java.io.DataInputStream
import java.io.DataOutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.nio.ByteBuffer
import java.nio.ByteOrder
import javax.crypto.Cipher
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * Client side of Wireless debugging pairing ("adb pair host:port CODE"), written from the
 * protocol description (ADR-004):
 *  1. TLS 1.3 to the pairing port;
 *  2. SPAKE2 (Ed25519) where the password = code + 64 bytes of TLS exported key material;
 *  3. both sides send their PeerInfo (our RSA key) encrypted with AES-128-GCM keyed from HKDF of
 *     the SPAKE2 output.
 * Packets: version(1) type(1) payloadSize(4, big endian) payload.
 */
class PairingClient(private val key: AdbKey) {

    class PairingException(message: String, cause: Throwable? = null) : Exception(message, cause)

    fun pair(host: String, port: Int, code: String, label: String) {
        val plain = Socket()
        try {
            plain.connect(InetSocketAddress(host, port), CONNECT_TIMEOUT_MS)
            plain.soTimeout = IO_TIMEOUT_MS
            val tls = AdbTls.handshake(plain, key)
            val exported = SSLSockets.exportKeyingMaterial(tls, EXPORT_LABEL, null, EXPORTED_KEY_SIZE)
                ?: throw PairingException("TLS tidak bisa mengekspor materi kunci")
            val password = code.toByteArray(Charsets.UTF_8) + exported

            val input = DataInputStream(tls.inputStream.buffered())
            val output = DataOutputStream(tls.outputStream.buffered())

            val spake = Spake2(CLIENT_NAME, SERVER_NAME, password)
            writePacket(output, TYPE_SPAKE2, spake.myMessage)
            val (type, serverMessage) = readPacket(input)
            if (type != TYPE_SPAKE2) throw PairingException("Balasan pairing tidak dikenal (type=$type)")
            val secret = try {
                spake.processMessage(serverMessage)
            } catch (e: IllegalArgumentException) {
                throw PairingException("Pesan SPAKE2 dari HP tidak valid", e)
            }

            val gcm = PairingCipher(secret)
            // PeerInfo is a fixed-size struct: type byte + data, zero padded to 8192 bytes.
            val info = ByteArray(PEER_INFO_SIZE)
            info[0] = PEER_INFO_RSA_KEY
            val data = key.pairingPeerInfoData(label)
            data.copyInto(info, destinationOffset = 1, endIndex = minOf(data.size, PEER_INFO_SIZE - 1))
            writePacket(output, TYPE_PEER_INFO, gcm.encrypt(info))
            val (peerType, peerInfo) = readPacket(input)
            if (peerType != TYPE_PEER_INFO) throw PairingException("Balasan PeerInfo tidak dikenal (type=$peerType)")
            try {
                gcm.decrypt(peerInfo)
            } catch (e: Exception) {
                throw PairingException("Kode pairing salah (dekripsi PeerInfo gagal)", e)
            }
        } catch (e: PairingException) {
            throw e
        } catch (e: java.io.IOException) {
            throw PairingException("Koneksi pairing gagal atau kode salah: ${e.message}", e)
        } finally {
            runCatching { plain.close() }
        }
    }

    private fun writePacket(out: DataOutputStream, type: Int, payload: ByteArray) {
        out.writeByte(VERSION)
        out.writeByte(type)
        out.writeInt(payload.size)
        out.write(payload)
        out.flush()
    }

    private fun readPacket(input: DataInputStream): Pair<Int, ByteArray> {
        val version = input.readUnsignedByte()
        val type = input.readUnsignedByte()
        val size = input.readInt()
        if (version != VERSION) throw PairingException("Versi pairing $version tidak didukung")
        if (size < 0 || size > MAX_PAYLOAD) throw PairingException("Ukuran paket pairing tidak wajar: $size")
        val payload = ByteArray(size)
        input.readFully(payload)
        return type to payload
    }

    /** HKDF-SHA256 -> AES-128-GCM; nonce = 12 bytes, little-endian message counter; no AAD. */
    private class PairingCipher(secret: ByteArray) {
        private val keySpec = SecretKeySpec(hkdf(secret, HKDF_INFO, 16), "AES")
        private var encCounter = 0L
        private var decCounter = 0L

        fun encrypt(data: ByteArray): ByteArray = run(Cipher.ENCRYPT_MODE, nonce(encCounter++), data)
        fun decrypt(data: ByteArray): ByteArray = run(Cipher.DECRYPT_MODE, nonce(decCounter++), data)

        private fun nonce(counter: Long): ByteArray =
            ByteBuffer.allocate(12).order(ByteOrder.LITTLE_ENDIAN).putLong(counter).array()

        private fun run(mode: Int, nonce: ByteArray, data: ByteArray): ByteArray {
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(mode, keySpec, GCMParameterSpec(128, nonce))
            return cipher.doFinal(data)
        }

        private fun hkdf(ikm: ByteArray, info: ByteArray, length: Int): ByteArray {
            val hmac = Mac.getInstance("HmacSHA256")
            hmac.init(SecretKeySpec(ByteArray(32), "HmacSHA256"))          // no salt = zero salt
            val prk = hmac.doFinal(ikm)
            hmac.init(SecretKeySpec(prk, "HmacSHA256"))
            hmac.update(info)
            hmac.update(1)
            return hmac.doFinal().copyOf(length)
        }
    }

    companion object {
        private const val VERSION = 1
        private const val TYPE_SPAKE2 = 0
        private const val TYPE_PEER_INFO = 1
        private const val PEER_INFO_RSA_KEY: Byte = 0
        private const val PEER_INFO_SIZE = 8192
        private const val MAX_PAYLOAD = PEER_INFO_SIZE * 2
        private const val EXPORTED_KEY_SIZE = 64
        private const val CONNECT_TIMEOUT_MS = 5_000
        private const val IO_TIMEOUT_MS = 15_000

        // C string literals in adbd: the terminating NUL is part of each name / the label.
        private const val EXPORT_LABEL = "adb-label\u0000"
        private val CLIENT_NAME = "adb pair client\u0000".toByteArray(Charsets.US_ASCII)
        private val SERVER_NAME = "adb pair server\u0000".toByteArray(Charsets.US_ASCII)
        private val HKDF_INFO = "adb pairing_auth aes-128-gcm key".toByteArray(Charsets.US_ASCII)
    }
}
