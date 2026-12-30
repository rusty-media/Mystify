# What native code finds by its name. R8 cannot see that and would remove or rename it.

# crates/mystify-android/src/android/jni_boundary.rs
-keep class io.github.thanhngochoang.mystify.MainActivity { *; }
-keep class io.github.thanhngochoang.mystify.Native { *; }

# GameActivity and its text input, from the C++ in android-activity
-keep class com.google.androidgamesdk.** { *; }

# Readable stack traces in crash reports
-keepattributes SourceFile,LineNumberTable
