# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# El plugin de sincronización se carga por reflexión desde Rust y usa
# anotaciones de Tauri; sin estas reglas el release lo ofusca y falla.
-keep class cl.apprutas.desktop.SafPlugin { *; }
-keep class cl.apprutas.desktop.LeerArgs { *; }
-keep class cl.apprutas.desktop.EscribirArgs { *; }
-keepclassmembers class * {
    @app.tauri.annotation.Command <methods>;
}
-keepclassmembers class * {
    @app.tauri.annotation.ActivityCallback <methods>;
}
-keep @app.tauri.annotation.TauriPlugin class * { *; }

# If your project uses WebView with JS, uncomment the following
# and specify the fully qualified class name to the JavaScript interface
# class:
#-keepclassmembers class fqcn.of.javascript.interface.for.webview {
#   public *;
#}

# Uncomment this to preserve the line number information for
# debugging stack traces.
#-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile