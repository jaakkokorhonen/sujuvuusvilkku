# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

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

# Säilytyssäännöt tulevat kirjastojen omista consumer-säännöistä, joten tähän ei tarvita omia:
# - @capacitor/android: consumerProguardFiles 'proguard-rules.pro' säilyttää kaikki
#   com.getcapacitor.Plugin-aliluokat kokonaan sekä annotaatiot, joten myös
#   @capacitor-community/sqlite ja @capacitor-community/background-geolocation, joilla ei ole omia sääntöjä.
#   https://github.com/ionic-team/capacitor/blob/main/android/capacitor/proguard-rules.pro
# - @capacitor/local-notifications: consumerProguardFiles "proguard-rules.pro".
# - net.zetetic:sqlcipher-android (sqlite-liitännäisen riippuvuus): AAR:n proguard.txt säilyttää net.zetetic.database.**.
# - Manifestissa esitellyt palvelut ja vastaanottimet R8 säilyttää itse.

# WorkManagerin Room-tietokanta luodaan heijastuksella. Julkaisu v0.0.1-testi.17 kaatui käynnistyessä,
# koska R8 poisti konstruktorin androidx.work.impl.WorkDatabase_Impl.<init>().
-keep class * extends androidx.room.RoomDatabase { <init>(); }

# Päätös 6.12.2026. MediaPipen AudioClassifier-asetusten protobuf-lite-viestien kentät säilytetään.
# Peruste. Protobuf-lite lukee kentät heijastuksella nimen perusteella, ja julkaisu v0.0.1-testi.20 jätti
# mikrofonin käynnistymättä, koska R8 poisti kentän platform_ ("Field platform_ ... not found").
-keepclassmembers class * extends com.google.protobuf.GeneratedMessageLite { <fields>; }

# Päätös 6.12.2026. MediaPipe ja sen käyttämä Flogger säilytetään karsimatta.
# Peruste. Julkaisu v0.0.1-testi.22 kaatui MediaPipen Graph-luokan alustukseen virheellä "no caller found on the stack",
# koska Flogger etsii kutsujaa pinosta luokkanimen perusteella ja R8 oli nimennyt luokat uudelleen.
-keep class com.google.mediapipe.** { *; }
-keep class com.google.common.flogger.** { *; }
-dontwarn com.google.mediapipe.**
