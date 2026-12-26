package com.laksa.deskpal.adb

import java.math.BigInteger
import java.security.MessageDigest
import java.security.SecureRandom

/**
 * SPAKE2 over the Ed25519 group, as spoken by adbd's Wireless debugging pairing (client = "Alice").
 *
 * Own implementation (ADR-002/004) on top of java.math.BigInteger. Written from the published
 * protocol description; not constant-time. That is acceptable here: it runs once per pairing,
 * against a peer on the same phone, with a 6-digit code that is single-use.
 */
class Spake2(
    private val myName: ByteArray,
    private val theirName: ByteArray,
    password: ByteArray,
    private val isClient: Boolean = true,
    random: SecureRandom = SecureRandom(),
) {
    private val passwordHash = sha512(password)
    private val passwordScalar: BigInteger
    private val privateScalar: BigInteger
    val myMessage: ByteArray

    init {
        // sc_reduce of the hash, then add multiples of L until the low 3 bits are zero
        // (clears the cofactor without changing the value mod L).
        var w = leToBigInt(passwordHash).mod(L)
        for (bit in 0..2) if (w.testBit(bit)) w += L.shiftLeft(bit)
        passwordScalar = w

        val seed = ByteArray(64).also(random::nextBytes)
        privateScalar = leToBigInt(seed).mod(L).shiftLeft(3)

        val mask = mul(if (isClient) M else N, passwordScalar)
        myMessage = encode(add(mul(BASE, privateScalar), mask))
    }

    /** Returns the 64-byte shared key, or throws if [theirMessage] is not a valid point. */
    fun processMessage(theirMessage: ByteArray): ByteArray {
        require(theirMessage.size == 32) { "SPAKE2 message must be 32 bytes" }
        val q = decode(theirMessage)
        val unmasked = add(q, negate(mul(if (isClient) N else M, passwordScalar)))
        val shared = encode(mul(unmasked, privateScalar))

        val digest = MessageDigest.getInstance("SHA-512")
        fun feed(data: ByteArray) {
            digest.update(ByteArray(8) { i -> (data.size.toLong() ushr (8 * i)).toByte() })
            digest.update(data)
        }
        if (isClient) {
            feed(myName); feed(theirName); feed(myMessage); feed(theirMessage)
        } else {
            feed(theirName); feed(myName); feed(theirMessage); feed(myMessage)
        }
        feed(shared)
        feed(passwordHash)
        return digest.digest()
    }

    private class Point(val x: BigInteger, val y: BigInteger)

    companion object {
        private val P = BigInteger.ONE.shiftLeft(255) - BigInteger.valueOf(19)
        private val L = BigInteger.ONE.shiftLeft(252) + BigInteger("27742317777372353535851937790883648493")
        private val D = BigInteger.valueOf(-121665).mod(P) * BigInteger.valueOf(121666).modInverse(P) % P
        private val SQRT_M1 = BigInteger.valueOf(2).modPow((P - BigInteger.ONE).shiftRight(2), P)
        private val IDENTITY = Point(BigInteger.ZERO, BigInteger.ONE)

        private val BASE = decode(hex("5866666666666666666666666666666666666666666666666666666666666666"))
        private val M = decode(hex("5ada7e4bf6ddd9adb6626d32131c6b5c51a1e347a3478f53cfcf441b88eed12e"))
        private val N = decode(hex("10e3df0ae37d8e7a99b5fe74b44672103dbddcbd06af680d71329a11693bc778"))

        private fun hex(s: String) = ByteArray(s.length / 2) { s.substring(it * 2, it * 2 + 2).toInt(16).toByte() }

        private fun sha512(data: ByteArray) = MessageDigest.getInstance("SHA-512").digest(data)

        private fun leToBigInt(bytes: ByteArray) = BigInteger(1, bytes.reversedArray())

        private fun add(a: Point, b: Point): Point {
            val dxy = D * a.x % P * b.x % P * a.y % P * b.y % P
            val x = (a.x * b.y + b.x * a.y) % P * (BigInteger.ONE + dxy).modInverse(P) % P
            val y = (a.y * b.y + a.x * b.x) % P * (BigInteger.ONE - dxy).mod(P).modInverse(P) % P
            return Point(x, y)
        }

        private fun negate(a: Point) = Point((P - a.x) % P, a.y)

        private fun mul(a: Point, k: BigInteger): Point {
            var result = IDENTITY
            for (i in k.bitLength() - 1 downTo 0) {
                result = add(result, result)
                if (k.testBit(i)) result = add(result, a)
            }
            return result
        }

        private fun encode(p: Point): ByteArray {
            val out = ByteArray(32)
            val yBytes = p.y.toByteArray().reversedArray()   // little-endian, may carry a sign byte
            for (i in 0 until minOf(32, yBytes.size)) out[i] = yBytes[i]
            if (p.x.testBit(0)) out[31] = (out[31].toInt() or 0x80).toByte()
            return out
        }

        private fun decode(bytes: ByteArray): Point {
            val sign = (bytes[31].toInt() ushr 7) and 1
            val y = leToBigInt(bytes.copyOf().also { it[31] = (it[31].toInt() and 0x7f).toByte() })
            require(y < P) { "invalid point" }
            val y2 = y * y % P
            val u = (y2 - BigInteger.ONE).mod(P)
            val v = (D * y2 + BigInteger.ONE) % P
            val x2 = u * v.modInverse(P) % P
            var x = x2.modPow((P + BigInteger.valueOf(3)).shiftRight(3), P)
            if ((x * x - x2).mod(P) != BigInteger.ZERO) x = x * SQRT_M1 % P
            require((x * x - x2).mod(P) == BigInteger.ZERO) { "point not on curve" }
            if (x.testBit(0) != (sign == 1)) x = (P - x) % P
            return Point(x, y)
        }
    }
}
