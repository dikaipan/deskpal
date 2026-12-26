package com.laksa.deskpal.link

/** Wire validation shared by the real receiver and JVM regression checks. */
object TransferRules {
    fun validName(name: String): Boolean = name.isNotBlank() && name != "." && name != ".." &&
        name.toByteArray(Charsets.UTF_8).size in 1..240 &&
        name.none { it == '/' || it == '\\' || it.code < 32 || it == '\uFFFD' }
    fun checkChunk(count: Int, remaining: Long) {
        require(count in 1..LinkProtocol.FILE_CHUNK && count.toLong() <= remaining) { "invalid file chunk" }
    }
    fun checkComplete(received: Long, expected: Long) {
        require(received == expected) { "file truncated" }
    }
}
