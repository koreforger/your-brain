package app.yourbrain.proof

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import androidx.work.*
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import java.util.concurrent.TimeUnit
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

object Bridge {
    init { System.loadLibrary("your_brain_core") }
    @Volatile private lateinit var root: File
    private external fun native(folder: String, request: String): String
    @Synchronized fun vault(op: String, alias: String, secret: String): String? = runCatching {
        require(alias.matches(Regex("[a-zA-Z0-9_-]+")))
        val file = AtomicFile(File(root, alias))
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        when (op) {
            "forget" -> { file.delete(); store.deleteEntry(alias); "" }
            "store" -> {
                val key = store.getKey(alias, null) as? SecretKey ?: KeyGenerator
                    .getInstance("AES", "AndroidKeyStore").apply {
                        init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                            .setBlockModes("GCM").setEncryptionPaddings("NoPadding").build())
                    }.generateKey()
                val cipher = Cipher.getInstance("AES/GCM/NoPadding")
                cipher.init(Cipher.ENCRYPT_MODE, key)
                require(cipher.iv.size == 12)
                val bytes = cipher.iv + cipher.doFinal(secret.toByteArray())
                val out = file.startWrite()
                try { out.write(bytes); file.finishWrite(out) }
                catch (e: Exception) { file.failWrite(out); throw e }
                ""
            }
            "read" -> {
                val bytes = file.readFully()
                val cipher = Cipher.getInstance("AES/GCM/NoPadding")
                cipher.init(Cipher.DECRYPT_MODE, store.getKey(alias, null), GCMParameterSpec(128, bytes, 0, 12))
                String(cipher.doFinal(bytes, 12, bytes.size - 12), Charsets.UTF_8)
            }
            else -> error("Unknown operation")
        }
    }.getOrNull()

    fun online(context:Context):Boolean {
        val cm=context.getSystemService(ConnectivityManager::class.java)
        return cm.getNetworkCapabilities(cm.activeNetwork)?.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)==true
    }
    fun call(context: Context, action: String, id: String = "", input: String = ""): JSONObject {
        root = context.noBackupFilesDir
        val online = online(context)
        val request = JSONObject().put("action", action).put("id", id).put("input", input).put("online", online)
        val state = JSONObject(native(root.absolutePath, request.toString()))
        if (state.has("error")) error(state.getString("error"))
        return state
    }

    // Read SQLite again under the planner lock. Never schedule from a stale UI result.
    private val planner = Any()
    fun plan(context: Context, finished: String = "") = synchronized(planner) {
        val state = call(context, "status")
        val queue = WorkManager.getInstance(context)
        val prefs = context.getSharedPreferences("jobs", Context.MODE_PRIVATE)
        val pending = mutableSetOf<String>()
        val spaces = state.getJSONArray("workspaces")
        val device = state.optJSONObject("device")?.getString("uid")
        for (i in 0 until spaces.length()) {
            val item = spaces.getJSONObject(i)
            if (item.isNull("due")) continue
            val id = item.getString("id")
            val name = "sync-$device-$id"
            val at = item.getLong("due")
            pending.add(name)
            if (item.optBoolean("running")) continue
            if (finished != name && prefs.getLong(name, Long.MAX_VALUE) <= at &&
                queue.getWorkInfosForUniqueWork(name).get().any { !it.state.isFinished }) continue
            val job = OneTimeWorkRequest.Builder(SyncJob::class.java)
                .setInputData(Data.Builder().putString("name",name).build())
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .setInitialDelay((at - System.currentTimeMillis()).coerceAtLeast(0),TimeUnit.MILLISECONDS)
                .build()
            queue.enqueueUniqueWork(name, if (finished == name) ExistingWorkPolicy.APPEND_OR_REPLACE else ExistingWorkPolicy.REPLACE,job).result.get()
            prefs.edit().putLong(name,at).commit()
        }
        for (name in prefs.all.keys - pending) {
            if (name != finished) queue.cancelUniqueWork(name)
            prefs.edit().remove(name).commit()
        }
    }
}

class SyncJob(context: Context, params: WorkerParameters): Worker(context,params) {
    override fun doWork(): Result = try {
        check(Bridge.online(applicationContext))
        Bridge.call(applicationContext,"work")
        Bridge.plan(applicationContext,inputData.getString("name").orEmpty())
        applicationContext.sendBroadcast(android.content.Intent("app.yourbrain.mobile.UPDATED").setPackage(applicationContext.packageName))
        Result.success()
    } catch (_: Exception) { Result.retry() }
}
