package com.kaiharimoto.mastertool

import android.content.Context
import android.util.Log
import androidx.sqlite.db.SupportSQLiteDatabase
import app.cash.sqldelight.db.SqlDriver
import app.cash.sqldelight.driver.android.AndroidSqliteDriver
import com.kaiharimoto.mastertool.core.data.DatabaseDriverFactory
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.db.MasterToolDatabase
import com.kaiharimoto.neue.platform.DamagedDatabase
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/** The app's database; [name] is another's only in a test. */
class AndroidDatabaseDriverFactory(
    private val context: Context,
    private val name: String = DatabaseFactory.DATABASE_NAME,
) : DatabaseDriverFactory {

    override fun create(): SqlDriver {
        // Sync asks what was ever set aside beside it: what was agreed by a library that is gone holds no more.
        DamagedDatabase.of(context.getDatabasePath(name))
        return AndroidSqliteDriver(
            schema = MasterToolDatabase.Schema,
            context = context,
            name = name,
            callback = KeepsDamaged(),
        )
    }

    /**
     * The library's own answer to a damaged database deletes the file, with every deck in it (B519). This one closes it and
     * sets it aside; the system then opens a new one in its place, once. Where it could not be set aside it stays, and the
     * opening fails as it was going to.
     */
    private class KeepsDamaged : AndroidSqliteDriver.Callback(MasterToolDatabase.Schema) {
        override fun onCorruption(db: SupportSQLiteDatabase) {
            val path = db.path
            runCatching { if (db.isOpen) db.close() }
            if (path.isNullOrBlank() || path == ":memory:") return
            val stamp = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.ROOT).format(Date())
            val aside = DamagedDatabase.setAside(File(path), stamp)
            Log.e("NeueDatabase", if (aside != null) "The database is damaged and was set aside as $aside" else "The database is damaged and could not be set aside: $path")
        }
    }
}
