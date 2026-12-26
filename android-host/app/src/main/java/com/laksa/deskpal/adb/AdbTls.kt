package com.laksa.deskpal.adb

import java.net.Socket
import java.security.Principal
import java.security.PrivateKey
import java.security.cert.X509Certificate
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.X509ExtendedKeyManager
import javax.net.ssl.X509TrustManager

/**
 * TLS 1.3 client setup shared by pairing and connect. The peer is adbd on this same phone with a
 * self-signed certificate, so server certificates are not validated: for pairing the SPAKE2
 * password is bound to the TLS session (exported key material), and for connect adbd is the
 * party that authenticates us.
 */
internal object AdbTls {
    private const val ALIAS = "deskpal-adb"

    private val trustAll = object : X509TrustManager {
        override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) = Unit
        override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) = Unit
        override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
    }

    private class FixedKeyManager(
        private val key: PrivateKey,
        private val chain: Array<X509Certificate>,
    ) : X509ExtendedKeyManager() {
        override fun chooseClientAlias(keyType: Array<out String>?, issuers: Array<out Principal>?, socket: Socket?) = ALIAS
        override fun chooseEngineClientAlias(keyType: Array<out String>?, issuers: Array<out Principal>?, engine: javax.net.ssl.SSLEngine?) = ALIAS
        override fun getClientAliases(keyType: String?, issuers: Array<out Principal>?) = arrayOf(ALIAS)
        override fun getCertificateChain(alias: String?) = chain
        override fun getPrivateKey(alias: String?) = key
        override fun getServerAliases(keyType: String?, issuers: Array<out Principal>?): Array<String>? = null
        override fun chooseServerAlias(keyType: String?, issuers: Array<out Principal>?, socket: Socket?): String? = null
    }

    /** Wraps [plain] (already connected) in a client-side TLS 1.3 socket and completes the handshake. */
    fun handshake(plain: Socket, key: AdbKey): SSLSocket {
        val context = SSLContext.getInstance("TLSv1.3")
        context.init(arrayOf(FixedKeyManager(key.privateKey, arrayOf(key.certificate))), arrayOf(trustAll), null)
        val socket = context.socketFactory.createSocket(
            plain, plain.inetAddress?.hostAddress ?: "localhost", plain.port, true,
        ) as SSLSocket
        socket.enabledProtocols = arrayOf("TLSv1.3")
        socket.startHandshake()
        return socket
    }
}
