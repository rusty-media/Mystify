package io.github.thanhngochoang.mystify

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.security.SecureRandom
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/** The same sealing as the Keystore one, with a key held in memory, since the JVM has no Keystore. */
private class SoftwareWrapper(private val secret: ByteArray, private val present: Boolean = true) : KeyWrapper {
    override fun wrap(plain: ByteArray): ByteArray {
        val iv = ByteArray(12).also { SecureRandom().nextBytes(it) }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, SecretKeySpec(secret, "AES"), GCMParameterSpec(128, iv))
        return iv + cipher.doFinal(plain)
    }

    override fun unwrap(sealed: ByteArray): ByteArray {
        if (!present) throw KeyUnavailableException("the key is gone")
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, SecretKeySpec(secret, "AES"), GCMParameterSpec(128, sealed, 0, 12))
        return cipher.doFinal(sealed, 12, sealed.size - 12)
    }
}

class KeyVaultTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val secret = ByteArray(32) { it.toByte() }
    private val key = ByteArray(32) { (it * 3).toByte() }

    private fun file() = File(folder.root, "keyvault/login.sealed")

    @Test
    fun noKeyYetIsNullAndNotAnError() {
        assertNull(KeyVault(file(), SoftwareWrapper(secret)).load())
    }

    @Test
    fun aSavedKeyComesBack() {
        KeyVault(file(), SoftwareWrapper(secret)).save(key)
        assertArrayEquals(key, KeyVault(file(), SoftwareWrapper(secret)).load())
    }

    @Test
    fun theFileDoesNotHoldTheKey() {
        KeyVault(file(), SoftwareWrapper(secret)).save(key)
        val raw = file().readBytes()
        assertFalse(String(raw, Charsets.ISO_8859_1).contains(String(key, Charsets.ISO_8859_1)))
    }

    @Test
    fun aSecondSaveIsRefusedAndKeepsTheFirstKey() {
        val vault = KeyVault(file(), SoftwareWrapper(secret))
        vault.save(key)
        assertThrows(KeyExistsException::class.java) { vault.save(ByteArray(32) { 9 }) }
        assertArrayEquals(key, vault.load())
    }

    @Test
    fun aLostWrappingKeyIsAnErrorAndTheFileStays() {
        KeyVault(file(), SoftwareWrapper(secret)).save(key)
        val before = file().readBytes()
        val locked = KeyVault(file(), SoftwareWrapper(secret, present = false))
        assertThrows(KeyUnavailableException::class.java) { locked.load() }
        // Not even a second try makes a new key, and saving over it is refused.
        assertThrows(KeyUnavailableException::class.java) { locked.load() }
        assertThrows(KeyExistsException::class.java) { locked.save(key) }
        assertArrayEquals(before, file().readBytes())
    }

    @Test
    fun aDamagedFileIsAnErrorAndNotAnEmptyAnswer() {
        KeyVault(file(), SoftwareWrapper(secret)).save(key)
        val damaged = file().readBytes().also { it[it.size - 1] = (it[it.size - 1] + 1).toByte() }
        file().writeBytes(damaged)
        val error = assertThrows(KeyUnavailableException::class.java) { KeyVault(file(), SoftwareWrapper(secret)).load() }
        assertEquals(AEADBadTagException::class.java, error.cause?.javaClass)
        assertArrayEquals(damaged, file().readBytes())
    }

    @Test
    fun aKeyOfTheWrongLengthIsRefused() {
        assertThrows(IllegalArgumentException::class.java) { KeyVault(file(), SoftwareWrapper(secret)).save(ByteArray(16)) }
        assertFalse(file().exists())
    }

    @Test
    fun noPartialFileIsLeftBehind() {
        KeyVault(file(), SoftwareWrapper(secret)).save(key)
        assertEquals(listOf("login.sealed"), file().parentFile!!.list()!!.toList())
    }
}
