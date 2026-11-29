package cl.apprutas.desktop

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.DocumentsContract
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class LeerArgs {
    lateinit var nombre: String
}

@InvokeArg
class EscribirArgs {
    lateinit var nombre: String
    lateinit var contenido: String
}

/**
 * Selector de carpeta con Storage Access Framework.
 *
 * Tauri no puede elegir carpetas en Android (el plugin de diálogo solo abre
 * archivos), así que este plugin abre ACTION_OPEN_DOCUMENT_TREE, persiste el
 * permiso y deja leer/escribir los snapshots en la carpeta elegida.
 */
@TauriPlugin
class SafPlugin(private val activity: Activity) : Plugin(activity) {
    private val prefs = activity.getSharedPreferences("rutas_saf", Activity.MODE_PRIVATE)

    private data class Documento(val nombre: String, val uri: Uri)

    private fun arbol(): Uri? =
        prefs.getString("carpeta", null)?.let { runCatching { Uri.parse(it) }.getOrNull() }

    private fun permisoVigente(tree: Uri): Boolean =
        activity.contentResolver.persistedUriPermissions.any {
            it.uri == tree && it.isReadPermission && it.isWritePermission
        }

    private fun nombreCarpeta(tree: Uri): String = runCatching {
        val docUri = DocumentsContract.buildDocumentUriUsingTree(
            tree,
            DocumentsContract.getTreeDocumentId(tree)
        )
        activity.contentResolver.query(
            docUri,
            arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME),
            null,
            null,
            null
        )?.use { cursor ->
            if (cursor.moveToFirst()) cursor.getString(0) else null
        }
    }.getOrNull() ?: "Carpeta elegida"

    private fun documentos(): List<Documento> {
        val tree = arbol() ?: throw IllegalStateException("No hay carpeta configurada")
        if (!permisoVigente(tree)) {
            throw IllegalStateException("El permiso de la carpeta se perdió; vuelve a elegirla")
        }

        val hijos = DocumentsContract.buildChildDocumentsUriUsingTree(
            tree,
            DocumentsContract.getTreeDocumentId(tree)
        )
        val cursor = activity.contentResolver.query(
            hijos,
            arrayOf(
                DocumentsContract.Document.COLUMN_DISPLAY_NAME,
                DocumentsContract.Document.COLUMN_DOCUMENT_ID,
                DocumentsContract.Document.COLUMN_MIME_TYPE
            ),
            null,
            null,
            null
        ) ?: return emptyList()

        val docs = mutableListOf<Documento>()
        cursor.use { c ->
            while (c.moveToNext()) {
                val nombre = c.getString(0)
                val id = c.getString(1)
                val mime = c.getString(2)
                if (nombre != null && id != null && mime != DocumentsContract.Document.MIME_TYPE_DIR) {
                    docs.add(Documento(nombre, DocumentsContract.buildDocumentUriUsingTree(tree, id)))
                }
            }
        }
        return docs
    }

    private fun buscar(nombre: String): Documento? =
        documentos().firstOrNull { it.nombre == nombre }

    private fun crear(nombre: String): Uri {
        val tree = arbol() ?: throw IllegalStateException("No hay carpeta configurada")
        val raiz = DocumentsContract.buildDocumentUriUsingTree(
            tree,
            DocumentsContract.getTreeDocumentId(tree)
        )
        return DocumentsContract.createDocument(
            activity.contentResolver,
            raiz,
            "application/json",
            nombre
        ) ?: throw IllegalStateException("No se pudo crear $nombre")
    }

    @Command
    fun elegirCarpeta(invoke: Invoke) {
        try {
            val intent = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE).apply {
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
                addFlags(Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION)
                addFlags(Intent.FLAG_GRANT_PREFIX_URI_PERMISSION)
            }
            startActivityForResult(invoke, intent, "elegirCarpetaResultado")
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo abrir el selector de carpetas")
        }
    }

    @ActivityCallback
    private fun elegirCarpetaResultado(invoke: Invoke, result: ActivityResult) {
        if (result.resultCode != Activity.RESULT_OK) {
            invoke.reject("Selección de carpeta cancelada")
            return
        }

        val tree = result.data?.data
        if (tree == null) {
            invoke.reject("No se recibió ninguna carpeta")
            return
        }

        try {
            activity.contentResolver.takePersistableUriPermission(
                tree,
                Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            )
        } catch (_: Exception) {
            // Algunos proveedores no permiten persistir; se intenta usar igual.
        }

        prefs.edit().putString("carpeta", tree.toString()).apply()

        val salida = JSObject()
        salida.put("configurada", true)
        salida.put("uri", tree.toString())
        salida.put("nombre", nombreCarpeta(tree))
        invoke.resolve(salida)
    }

    @Command
    fun estado(invoke: Invoke) {
        val tree = arbol()
        val vigente = tree != null && permisoVigente(tree)

        val salida = JSObject()
        salida.put("configurada", vigente)
        salida.put("uri", if (vigente) tree.toString() else "")
        salida.put("nombre", if (vigente) nombreCarpeta(tree) else "")
        invoke.resolve(salida)
    }

    @Command
    fun listar(invoke: Invoke) {
        try {
            val salida = JSObject()
            salida.put("archivos", JSArray.from(documentos().map { it.nombre }.toTypedArray()))
            invoke.resolve(salida)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo listar la carpeta")
        }
    }

    @Command
    fun leer(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(LeerArgs::class.java)
            val doc = buscar(args.nombre)
                ?: throw IllegalStateException("No existe ${args.nombre}")

            val texto = activity.contentResolver.openInputStream(doc.uri)
                ?.bufferedReader(Charsets.UTF_8)
                ?.use { it.readText() }
                ?: throw IllegalStateException("No se pudo abrir ${args.nombre}")

            val salida = JSObject()
            salida.put("contenido", texto)
            invoke.resolve(salida)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo leer el archivo")
        }
    }

    @Command
    fun escribir(invoke: Invoke) {
        try {
            val args = invoke.parseArgs(EscribirArgs::class.java)
            val uri = buscar(args.nombre)?.uri ?: crear(args.nombre)

            val salida = try {
                activity.contentResolver.openOutputStream(uri, "wt")
            } catch (_: Exception) {
                activity.contentResolver.openOutputStream(uri, "w")
            } ?: throw IllegalStateException("No se pudo escribir ${args.nombre}")

            salida.use { it.write(args.contenido.toByteArray(Charsets.UTF_8)) }

            val respuesta = JSObject()
            respuesta.put("ok", true)
            invoke.resolve(respuesta)
        } catch (e: Exception) {
            invoke.reject(e.message ?: "No se pudo escribir el archivo")
        }
    }

    @Command
    fun quitar(invoke: Invoke) {
        val tree = arbol()
        if (tree != null) {
            try {
                activity.contentResolver.releasePersistableUriPermission(
                    tree,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                )
            } catch (_: Exception) {
                // Si ya no estaba persistido, no hay nada que liberar.
            }
        }
        prefs.edit().remove("carpeta").apply()
        invoke.resolve(JSObject())
    }
}
