package com.qiyu.moonny.security

import android.content.Context
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.security.keystore.StrongBoxUnavailableException
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Wraps and unwraps the Rust-generated 32-byte DEK using a non-exportable
 * hardware-backed Android Keystore KEK (StrongBox preferred, TEE fallback).
 */
class KeystoreVault(context: Context) {
    private val alias = "qiyu_kek_v1"
    private val vaultFile = File(context.filesDir, "vault.key")

    fun hasWrappedDek(): Boolean = vaultFile.exists()

    fun wrapAndStoreDek(rawDekFromRust: ByteArray) {
        val kek = getOrCreateKek()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, kek)
        val iv = cipher.iv
        val ciphertext = cipher.doFinal(rawDekFromRust)
        vaultFile.writeBytes(byteArrayOf(iv.size.toByte()) + iv + ciphertext)
    }

    fun unwrapDek(): ByteArray? {
        if (!vaultFile.exists()) return null
        val blob = vaultFile.readBytes()
        if (blob.size < 16) return null
        val ivLen = blob[0].toInt() and 0xFF
        val iv = blob.copyOfRange(1, 1 + ivLen)
        val ct = blob.copyOfRange(1 + ivLen, blob.size)
        val kek = getOrCreateKek()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, kek, GCMParameterSpec(128, iv))
        return cipher.doFinal(ct)
    }

    private fun getOrCreateKek(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(alias, null) as? SecretKey)?.let { return it }

        val kg = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val builder = KeyGenParameterSpec.Builder(
            alias,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            try {
                kg.init(builder.setIsStrongBoxBacked(true).build())
                return kg.generateKey()
            } catch (_: StrongBoxUnavailableException) {
                // Fallback to TEE-backed Keystore
            }
        }
        kg.init(builder.build())
        return kg.generateKey()
    }
}
