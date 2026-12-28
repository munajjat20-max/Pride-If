package com.nazif.statuslocal

import android.app.Activity
import android.content.ComponentCallbacks2
import android.content.Intent
import android.content.res.Configuration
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
    var slot: Int = 0
    var path: String = ""
    var nCtx: Int = 4096
    var nThreads: Int = 4
    var nGpuLayers: Int = 0
}

@InvokeArg
class UnloadModelArgs {
    var slot: Int = 0
}

@InvokeArg
class GenerateArgs {
    var slot: Int = 0
    var prompt: String = ""
    var maxTokens: Int = 220
    var temperature: Float = 0.72f
    var jsonStop: Boolean = false
}

@InvokeArg
class GenerateChatArgs {
    var slot: Int = 0
    var roles: Array<String> = emptyArray()
    var contents: Array<String> = emptyArray()
    var maxTokens: Int = 180
    var temperature: Float = 0.72f
    var jsonStop: Boolean = false
}

@InvokeArg
class BenchmarkArgs {
    var slot: Int = 0
    var genTokens: Int = 64
}

@TauriPlugin
class LocalLlamaPlugin(private val activity: Activity) : Plugin(activity) {
    private val worker = Executors.newSingleThreadExecutor()

    private external fun nativeLoadSlot(
        slot: Int,
        path: String,
        nCtx: Int,
        nThreads: Int,
        nGpuLayers: Int
    ): Boolean

    private external fun nativeUnloadSlot(slot: Int)
    private external fun nativeIsSlotLoaded(slot: Int): Boolean
    private external fun nativeGenerateSlot(
        slot: Int,
        prompt: String,
        maxTokens: Int,
        temperature: Float,
        jsonStop: Boolean
    ): String

    private external fun nativeGenerateChatSlot(
        slot: Int,
        roles: Array<String>,
        contents: Array<String>,
        maxTokens: Int,
        temperature: Float,
        jsonStop: Boolean
    ): String

    private external fun nativeBenchmarkSlot(slot: Int, genTokens: Int): String
    private external fun nativeLastError(): String
    private external fun nativeCancel()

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

    init {
        activity.application?.registerComponentCallbacks(object : ComponentCallbacks2 {
            override fun onTrimMemory(level: Int) {
                if (libLoaded && level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW) {
                    worker.execute {
                        // Release Story slot (1) first under ColorOS memory pressure
                        nativeUnloadSlot(1)
                    }
                }
            }
            override fun onConfigurationChanged(newConfig: Configuration) {}
            override fun onLowMemory() {
                if (libLoaded) {
                    worker.execute { nativeUnloadSlot(1) }
                }
            }
        })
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
            val ok = nativeLoadSlot(args.slot, args.path, args.nCtx, args.nThreads, args.nGpuLayers)
            if (ok) {
                val res = JSObject()
                res.put("loaded", true)
                res.put("slot", args.slot)
                res.put("path", args.path)
                invoke.resolve(res)
            } else {
                val err = nativeLastError().ifBlank { "nativeLoadSlot failed for ${args.path}" }
                invoke.reject(err)
            }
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
            val text = nativeGenerateSlot(args.slot, args.prompt, args.maxTokens, args.temperature, args.jsonStop)
            val res = JSObject()
            res.put("text", text)
            invoke.resolve(res)
        }
    }

    @Command
    fun generateChat(invoke: Invoke) {
        if (!libLoaded) {
            invoke.reject("libllama_jni.so not loaded in this APK build")
            return
        }
        val args = invoke.parseArgs(GenerateChatArgs::class.java)
        worker.execute {
            val text = nativeGenerateChatSlot(
                args.slot,
                args.roles,
                args.contents,
                args.maxTokens,
                args.temperature,
                args.jsonStop
            )
            val res = JSObject()
            res.put("text", text)
            invoke.resolve(res)
        }
    }

    @Command
    fun benchmark(invoke: Invoke) {
        if (!libLoaded) {
            invoke.reject("libllama_jni.so not loaded in this APK build")
            return
        }
        val args = invoke.parseArgs(BenchmarkArgs::class.java)
        worker.execute {
            val json = nativeBenchmarkSlot(args.slot, args.genTokens)
            val res = JSObject()
            res.put("json", json)
            invoke.resolve(res)
        }
    }

    @Command
    fun cancelGeneration(invoke: Invoke) {
        if (libLoaded) nativeCancel()
        val res = JSObject()
        res.put("cancelled", true)
        invoke.resolve(res)
    }

    @Command
    fun unloadModel(invoke: Invoke) {
        val args = invoke.parseArgs(UnloadModelArgs::class.java)
        worker.execute {
            if (libLoaded) nativeUnloadSlot(args.slot)
            val res = JSObject()
            res.put("unloaded", true)
            res.put("slot", args.slot)
            invoke.resolve(res)
        }
    }
}
