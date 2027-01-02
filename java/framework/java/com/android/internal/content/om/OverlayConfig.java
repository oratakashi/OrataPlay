package com.android.internal.content.om;

/**
 * Pengganti kelas framework. Aslinya memindai overlay RRO di partisi; overlay itu ditunda
 * (P2-06), jadi tidak ada idmap yang dibuat.
 */
public class OverlayConfig {
    private static final OverlayConfig INSTANCE = new OverlayConfig();

    public static OverlayConfig getZygoteInstance() {
        return INSTANCE;
    }

    public String[] createImmutableFrameworkIdmapsInZygote() {
        return new String[0];
    }
}
