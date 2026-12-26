package com.laksa.deskpal.link.security

import java.security.MessageDigest
import java.security.SecureRandom

/**
 * Numeric comparison with a nonce commitment (ADR-009 decision 3). The phone commits to its nonce
 * before it sees the laptop's, so a man in the middle cannot search for certificates that give
 * both sides the same code.
 */
object PairingCode {
    const val NONCE_SIZE = 32
    private val COMMIT_LABEL = "LLNK-commit".toByteArray()
    private val CODE_LABEL = "LLNK-code".toByteArray()

    fun nonce(): ByteArray = ByteArray(NONCE_SIZE).also { SecureRandom().nextBytes(it) }

    fun commitment(hostFp: ByteArray, clientFp: ByteArray, hostNonce: ByteArray): ByteArray =
        LinkIdentity.sha256(COMMIT_LABEL, hostFp, clientFp, hostNonce)

    /** Six digits, zero-padded, e.g. "042917". */
    fun code(hostFp: ByteArray, clientFp: ByteArray, hostNonce: ByteArray, clientNonce: ByteArray): String {
        val h = LinkIdentity.sha256(CODE_LABEL, hostFp, clientFp, hostNonce, clientNonce)
        val v = ((h[0].toLong() and 0xFF) shl 24) or ((h[1].toLong() and 0xFF) shl 16) or
            ((h[2].toLong() and 0xFF) shl 8) or (h[3].toLong() and 0xFF)
        return "%06d".format(v % 1_000_000)
    }

    fun equal(a: ByteArray, b: ByteArray) = MessageDigest.isEqual(a, b)

    /** "042 917" for display. */
    fun display(code: String) = code.take(3) + " " + code.drop(3)
}
