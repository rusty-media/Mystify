package io.github.thanhngochoang.mystify

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/** The key exists but cannot be opened. Never answer this with a new key: it would lock the login out. */
class KeyUnavailableException(message: String, cause: Throwable? = null) : Exception(message, cause)

/** A key is already saved. `save` refuses to replace it. */
class KeyExistsException : Exception("a login key is already saved")

/** Seals bytes with a key that stays inside the phone's secure hardware. */
interface KeyWrapper {
    fun wrap(plain: ByteArray): ByteArray

    /** Must fail, and not make anything, when the wrapping key is gone. */
    fun unwrap(sealed: ByteArray): ByteArray
}

/**
 * Keeps a random 32-byte key in `file`, sealed by [wrapper]. Rust uses it to encrypt the Spotify
 * login (`session.json`); see `login/keychain.rs` for the same thing on macOS.
 */
class KeyVault(private val file: File, private val wrapper: KeyWrapper) {
    /** The key, or null when none was saved yet. Throws [KeyUnavailableException] when it cannot be opened. */
    @Synchronized
    fun load(): ByteArray? {
        if (!file.exists()) return null
        val key = try {
            wrapper.unwrap(file.readBytes())
        } catch (e: KeyUnavailableException) {
            throw e
        } catch (e: Exception) {
            throw KeyUnavailableException("the saved login key does not open", e)
        }
        if (key.size != KEY_LEN) throw KeyUnavailableException("the saved login key has ${key.size} bytes")
        return key
    }

    /** Saves a new key. Throws [KeyExistsException] when there is one, so a lost key is never replaced by accident. */
    @Synchronized
    fun save(key: ByteArray) {
        require(key.size == KEY_LEN) { "the login key must have $KEY_LEN bytes" }
        if (file.exists()) throw KeyExistsException()
        val sealed = wrapper.wrap(key)
        file.parentFile?.mkdirs()
        val partial = File(file.parentFile, file.name + ".part")
        FileOutputStream(partial).use {
            it.write(sealed)
            it.fd.sync()
        }
        Files.move(partial.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE)
    }

    companion object {
        const val KEY_LEN = 32
    }
}

/** The wrapping key is an AES-256-GCM key of the Android Keystore that cannot be exported. */
class KeystoreWrapper(private val alias: String = "mystify-login-key") : KeyWrapper {
    private fun store() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    override fun wrap(plain: ByteArray): ByteArray {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, existingOrNewKey())
        cipher.updateAAD(AAD)
        return byteArrayOf(VERSION) + cipher.iv + cipher.doFinal(plain)
    }

    override fun unwrap(sealed: ByteArray): ByteArray {
        if (sealed.size < 1 + IV_LEN + TAG_LEN || sealed[0] != VERSION) {
            throw KeyUnavailableException("the saved login key has an unknown format")
        }
        val key = store().getKey(alias, null) as? SecretKey
            ?: throw KeyUnavailableException("the Keystore key for the login is gone")
        try {
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_LEN * 8, sealed, 1, IV_LEN))
            cipher.updateAAD(AAD)
            return cipher.doFinal(sealed, 1 + IV_LEN, sealed.size - 1 - IV_LEN)
        } catch (e: Exception) {
            throw KeyUnavailableException("the Keystore cannot open the saved login key", e)
        }
    }

    private fun existingOrNewKey(): SecretKey {
        (store().getKey(alias, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .setRandomizedEncryptionRequired(true)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            .apply { init(spec) }
            .generateKey()
    }

    private companion object {
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val VERSION: Byte = 1
        const val IV_LEN = 12
        const val TAG_LEN = 16
        val AAD = "mystify-login-key-v1".toByteArray()
    }
}
