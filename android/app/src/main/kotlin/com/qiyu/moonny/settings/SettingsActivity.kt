package com.qiyu.moonny.settings

import android.content.Intent
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.qiyu.moonny.theme.ThemeManager

class SettingsActivity : ComponentActivity() {
    @OptIn(ExperimentalMaterial3Api::class)
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val themeManager = ThemeManager(this)

        setContent {
            MaterialTheme {
                val themes = remember { themeManager.listBuiltInThemes() }
                val active by themeManager.currentTheme.collectAsState()
                var statusText by remember { mutableStateOf("纯离线运行 · 零网络权限") }

                val importThemeLauncher = rememberLauncherForActivityResult(
                    ActivityResultContracts.OpenDocument()
                ) { uri ->
                    uri?.let {
                        contentResolver.openInputStream(it)?.use { stream ->
                            themeManager.importThemeZip(stream)
                                .onSuccess { cfg ->
                                    themeManager.selectTheme(cfg.id)
                                    statusText = "已导入并应用本地皮肤：${cfg.name}"
                                }
                                .onFailure { err ->
                                    statusText = "皮肤导入失败：${err.message}"
                                }
                        }
                    }
                }

                Scaffold(topBar = {
                    TopAppBar(title = { Text("栖语输入法 (com.qiyu.moonny)") })
                }) { padding ->
                    LazyColumn(
                        modifier = Modifier
                            .padding(padding)
                            .padding(16.dp)
                            .fillMaxSize(),
                        verticalArrangement = Arrangement.spacedBy(12.dp)
                    ) {
                        item {
                            Text(statusText, style = MaterialTheme.typography.bodyMedium)
                            Spacer(Modifier.height(8.dp))
                            Button(onClick = {
                                startActivity(Intent(Settings.ACTION_INPUT_METHOD_SETTINGS))
                            }) {
                                Text("在系统设置中启用栖语输入法")
                            }
                        }

                        item {
                            OutlinedButton(onClick = {
                                importThemeLauncher.launch(arrayOf("application/zip", "application/octet-stream"))
                            }) {
                                Text("手动导入本地皮肤包 (.imetheme)")
                            }
                        }

                        item {
                            Text("内置主题皮肤", style = MaterialTheme.typography.titleMedium)
                        }

                        items(themes) { item ->
                            val isSelected = item.id == active.id
                            Card(
                                onClick = {
                                    themeManager.selectTheme(item.id)
                                    statusText = "已切换皮肤：${item.name}"
                                },
                                modifier = Modifier.fillMaxWidth()
                            ) {
                                Row(
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .padding(16.dp),
                                    horizontalArrangement = Arrangement.SpaceBetween
                                ) {
                                    Text(item.name, style = MaterialTheme.typography.bodyLarge)
                                    Text(if (isSelected) "当前使用" else "点击切换")
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
