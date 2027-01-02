package android.security.net.config;

import android.content.Context;

/**
 * Pengganti kelas framework. Yang asli memasang conscrypt, yang butuh library native.
 *
 * <p>shortcut: {@code networkSecurityConfig} aplikasi belum diterapkan dan tidak ada provider
 * TLS; keduanya dikerjakan bersama jaringan di Fase 3.
 */
public final class NetworkSecurityConfigProvider {
    private NetworkSecurityConfigProvider() {}

    public static void install(Context context) {}

    public static void handleNewApplication(Context context) {}
}
