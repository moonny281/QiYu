package com.qiyu.moonny.ui

import android.graphics.Paint

object EmojiData {
    val categories: List<Pair<String, String>> = listOf(
        "😀" to "😀 😃 😄 😁 😆 😅 😂 🤣 😊 😇 🙂 🙃 😉 😌 😍 🥰 😘 😗 😙 😚 😋 😛 😝 😜 🤪 🤨 🧐 🤓 😎 🥳 😏 😒 😞 😔 😟 😕 🙁 😣 😖 😫 😩 🥺 😢 😭 😤 😠 😡 🤬 🤯 😳 🥵 🥶 😱 😨 😰 😥 😓 🤗 🤔 🤭 🤫 🤥 😶 😐 😑 😬 🙄 😯 😦 😧 😮 😲 🥱 😴 🤤 😪 😵 🤐 🥴 🤢 🤮 🤧 😷 🤒 🤕 🤑 🤠",
        "👍" to "👍 👎 👌 ✌️ 🤞 🤟 🤘 🤙 👈 👉 👆 👇 ☝️ ✋ 🤚 🖐 🖖 👋 🤝 🙏 ✍️ 💪 👏 🙌 👐 🤲 🫶 🫡 🤌 👀 👂 👃 🧠 👅 👄 💋",
        "🐶" to "🐶 🐱 🐭 🐹 🐰 🦊 🐻 🐼 🐨 🐯 🦁 🐮 🐷 🐸 🐵 🙈 🙉 🙊 🐔 🐧 🐦 🐤 🦆 🦅 🦉 🦇 🐺 🐗 🐴 🦄 🐝 🐛 🦋 🐌 🐞 🐜 🐢 🐍 🦎 🐙 🦑 🦐 🦀 🐡 🐠 🐟 🐬 🐳 🐋 🦈 🐊 🐘 🦒 🐑 🐐 🌸 🌹 🌻 🌲 🌴 🍀 🍁",
        "🍔" to "🍎 🍊 🍋 🍌 🍉 🍇 🍓 🍒 🍑 🥭 🍍 🥝 🍅 🥑 🌽 🥕 🥔 🍞 🧀 🍳 🥞 🥓 🍔 🍟 🍕 🌭 🌮 🍜 🍝 🍣 🍱 🍙 🍚 🍤 🍦 🍰 🎂 🍩 🍪 🍫 🍿 ☕ 🍵 🍺 🍻 🥂 🍷 🍹 🥤",
        "⚽" to "⚽ 🏀 🏈 ⚾ 🎾 🏐 🏓 🏸 🥊 🎯 ⛳ 🎮 🕹 🎲 🧩 🎵 🎤 🎧 🎸 🎹 🎬 🎨 📚 🏆 🥇 🥈 🥉 🎉 🎊 🎁 🎈",
        "🚗" to "🚗 🚕 🚌 🚎 🚓 🚑 🚒 🚚 🚲 🛵 🏍 🚄 🚅 🚆 🚇 ✈️ 🚀 🚁 ⛵ 🚢 🏠 🏢 🏥 🏫 🏖 🏔 🌋 🗼 🌃 🌈 ⭐ 🌙 ☀️ ☁️ ❄️ 🔥 💧",
        "💡" to "📱 💻 ⌨️ 🖥 📷 📺 ⏰ 💡 🔋 🔌 💰 💳 🔑 🔒 🔓 🛒 📦 ✉️ 📌 📎 ✂️ 🔧 🔨 ⚙️ 🔍 🧭 🎒 👓 👕 👗 👟 💍 🌂",
        "❤️" to "❤️ 🧡 💛 💚 💙 💜 🖤 🤍 💔 💕 💖 💯 ✅ ❌ ⭕ ❓ ❗ ⚠️ 🚫 ✔️ ➕ ➖ ➡️ ⬅️ ⬆️ ⬇️ 🔴 🟠 🟡 🟢 🔵 🟣 ⚫ ⚪ 🔔 ♻️",
    )

    private val cache = HashMap<Int, List<String>>()

    /** Emoji of a category, filtered to glyphs the device font can actually draw. */
    fun items(index: Int): List<String> = cache.getOrPut(index) {
        val p = Paint()
        categories[index].second.split(' ').filter { it.isNotEmpty() && p.hasGlyph(it) }
    }
}
