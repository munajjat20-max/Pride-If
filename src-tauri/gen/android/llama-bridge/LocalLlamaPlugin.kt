package com.nazif.statuslocal

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.io.FileOutputStream
import java.util.concurrent.Executors

@InvokeArg
class LoadModelArgs {
    var path: String = ""
    var nCtx: Int = 4096
    var nThreads: Int = 4
}

@InvokeArg
class GenerateArgs {
    var prompt: String = ""
    var maxTokens: Int = 256
    var temperature: Float = 0.72f
}

@TauriPlugin
class LocalLlamaPlugin(private val activity: Activity) : Plugin(activity) {
    private val worker = Executors.newSingleThreadExecutor()

    private external fun nativeLoadModel(path: String, nCtx: Int, nThreads: Int): Boolean
    private external fun nativeUnloadModel()
    private external fun nativeIsLoaded(): Boolean
    private external fun nativeGenerate(prompt: String, maxTokens: Int, temperature: Float): String

    companion object {
        private var libLoaded = false
        init {
            try {
                System.loadLibrary("llama_jni")
                libLoaded = true
            } catch (_: Throwable) {
                libLoaded = false
            }
        }
    }

    @Command
    fun pickGgufModel(invoke: Invoke) {
        val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
            addCategory(Intent.CATEGORY_OPENABLE)
            type = "*/*"
        }
        startActivityForResult(invoke, intent, "handleGgufPicked")
    }

    @ActivityCallback
    private fun handleGgufPicked(invoke: Invoke, result: ActivityResult) {
        val uri: Uri? = result.data?.data
        if (result.resultCode != Activity.RESULT_OK || uri == null) {
            invoke.reject("Model selection cancelled")
            return
        }

        worker.execute {
            try {
                val rawName = resolveDisplayName(uri) ?: "model.gguf"
                val safeName = rawName.replace(Regex("[^A-Za-z0-9._-]"), "_")
                val modelsDir = File(activity.filesDir, "models")
                if (!modelsDir.exists()) modelsDir.mkdirs()
                val dest = File(modelsDir, safeName)

                activity.contentResolver.openInputStream(uri)?.use { input ->
                    FileOutputStream(dest).use { output ->
                        input.copyTo(output, bufferSize = 64 * 1024)
                    }
                } ?: run {
                    invoke.reject("Could not open selected GGUF file")
                    return@execute
                }

                val res = JSObject()
                res.put("path", dest.absolutePath)
                res.put("name", safeName)
                res.put("sizeBytes", dest.length())
                invoke.resolve(res)
            } catch (t: Throwable) {
                invoke.reject("Failed to import GGUF: ${t.message ?: t.javaClass.simpleName}")
            }
        }
    }

    private fun resolveDisplayName(uri: Uri): String? {
        activity.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) return cursor.getString(idx)
                }
            }
        return uri.lastPathSegment?.substringAfterLast('/')
    }

    @Command
    fun loadModel(invoke: Invoke) {
        if (!libLoaded) {
            invoke.reject("libllama_jni.so not loaded in this APK build")
            return
        }
        val args = invoke.parseArgs(LoadModelArgs::class.java)
        if (args.path.isBlank()) {
            invoke.reject("GGUF path is empty")
            return
        }
        worker.execute {
            val ok = nativeLoadModel(args.path, args.nCtx, args.nThreads)
            val res = JSObject()
            res.put("loaded", ok)
            res.put("path", args.path)
            if (ok) invoke.resolve(res) else invoke.reject("nativeLoadModel failed for ${args.path}")
        }
    }

    @Command
    fun generate(invoke: Invoke) {
        if (!libLoaded) {
            invoke.reject("libllama_jni.so not loaded in this APK build")
            return
        }
        val args = invoke.parseArgs(GenerateArgs::class.java)
        worker.execute {
            val text = nativeGenerate(args.prompt, args.maxTokens, args.temperature)
            val res = JSObject()
            res.put("text", text)
            invoke.resolve(res)
        }
    }

    @Command
    fun unloadModel(invoke: Invoke) {
        worker.execute {
            if (libLoaded) nativeUnloadModel()
            val res = JSObject()
            res.put("unloaded", true)
            invoke.resolve(res)
        }
    }
}
