# Keep JNA & UniFFI native bridge classes
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class uniffi.** { *; }

# JNA includes desktop-only AWT/Swing references that do not exist on Android
-dontwarn java.awt.**
-dontwarn java.beans.**
-dontwarn javax.swing.**
-dontwarn com.sun.jna.**

# TinyIME JNI symbols are looked up by name
-keep class com.tinyime.sdk.TinyImeNative { *; }
