# Keep JNA & UniFFI native bridge classes
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class uniffi.** { *; }

# JNA includes desktop-only AWT/Swing references that do not exist on Android
-dontwarn java.awt.**
-dontwarn java.beans.**
-dontwarn javax.swing.**
-dontwarn com.sun.jna.**

# Keep kotlinx.serialization models for theme JSON parsing
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.AnnotationsKt
-keepclassmembers class com.qiyu.moonny.theme.** {
    *** Companion;
}
-keepclasseswithmembers class com.qiyu.moonny.theme.** {
    kotlinx.serialization.KSerializer serializer(...);
}
