package com.laksa.deskpal.link.security

import java.net.InetSocketAddress
import java.net.Socket
import java.security.Principal
import java.security.PrivateKey
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLEngine
import javax.net.ssl.SSLServerSocket
import javax.net.ssl.SSLSocket
import javax.net.ssl.X509ExtendedKeyManager
import javax.net.ssl.X509ExtendedTrustManager

/**
 * TLS 1.3 server sockets for Deskpal Link (ADR-009): the phone's Keystore identity, and a mandatory
 * client certificate that is accepted at the TLS layer and judged afterwards by its fingerprint
 * (trusted -> session, unknown -> pairing). No CA chains anywhere.
 */
object LinkTls {
    private const val PROTOCOL = "TLSv1.3"

    fun serverSocket(port: Int, identity: LinkIdentity.Identity): SSLServerSocket {
        val context = SSLContext.getInstance(PROTOCOL)
        context.init(arrayOf(IdentityKeyManager(identity)), arrayOf(AnyClientCertificate), null)
        return (context.serverSocketFactory.createServerSocket() as SSLServerSocket).apply {
            reuseAddress = true
            enabledProtocols = arrayOf(PROTOCOL)
            needClientAuth = true
            bind(InetSocketAddress(port))
        }
    }

    /** Completes the handshake and returns the client's certificate fingerprint (SHA-256 of DER). */
    fun handshake(socket: SSLSocket, timeoutMs: Int): ByteArray {
        socket.soTimeout = timeoutMs
        socket.startHandshake()
        val cert = socket.session.peerCertificates.firstOrNull() as? X509Certificate
            ?: throw CertificateException("no client certificate")
        return LinkIdentity.sha256(cert.encoded)
    }

    private class IdentityKeyManager(private val identity: LinkIdentity.Identity) : X509ExtendedKeyManager() {
        private val alias = LinkIdentity.ALIAS
        override fun chooseServerAlias(keyType: String?, issuers: Array<out Principal>?, socket: Socket?) = alias
        override fun chooseEngineServerAlias(keyType: String?, issuers: Array<out Principal>?, engine: SSLEngine?) = alias
        override fun getServerAliases(keyType: String?, issuers: Array<out Principal>?) = arrayOf(alias)
        override fun getCertificateChain(alias: String?): Array<X509Certificate> = arrayOf(identity.certificate)
        override fun getPrivateKey(alias: String?): PrivateKey = identity.privateKey
        override fun chooseClientAlias(keyType: Array<out String>?, issuers: Array<out Principal>?, socket: Socket?): String? = null
        override fun getClientAliases(keyType: String?, issuers: Array<out Principal>?): Array<String>? = null
    }

    /** Every self-signed client certificate passes the handshake; LinkServer decides by fingerprint. */
    private object AnyClientCertificate : X509ExtendedTrustManager() {
        override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) = requireCert(chain)
        override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?, socket: Socket?) = requireCert(chain)
        override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?, engine: SSLEngine?) = requireCert(chain)
        override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) = throw CertificateException("server role only")
        override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?, socket: Socket?) = throw CertificateException("server role only")
        override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?, engine: SSLEngine?) = throw CertificateException("server role only")
        override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()

        private fun requireCert(chain: Array<out X509Certificate>?) {
            if (chain.isNullOrEmpty()) throw CertificateException("client certificate required")
        }
    }
}
