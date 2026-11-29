# UniFFI/JNA loads these generated interface names through reflection.
-keep class org.stremio.core.generated.** { *; }
-keep class com.sun.jna.** { *; }
# Expo v2 discovers the annotated module through a generated provider.
-keep class org.stremio.core.StremioCoreModule { *; }
