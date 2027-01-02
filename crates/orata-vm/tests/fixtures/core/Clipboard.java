import android.content.ClipData;
import android.net.Uri;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;

/**
 * {@code IClipboard} di atas clipboard host palsu dari {@code tests/clipboard.rs}. Host itu
 * meniru aplikasi lain sesudah menerima "LUAR", dan menolak membaca sesudah "BUTA".
 */
public class Clipboard {
    private static Object service;
    private static int changes;

    public static void main(String[] args) throws Exception {
        Class<?> services = Class.forName("orata.Services", true, Clipboard.class.getClassLoader());
        services.getMethod("install").invoke(null);
        Object binder = Class.forName("android.os.ServiceManager")
                .getMethod("getService", String.class)
                .invoke(null, "clipboard");
        service = Class.forName("android.content.IClipboard$Stub")
                .getMethod("asInterface", Class.forName("android.os.IBinder"))
                .invoke(null, binder);

        // Isi Windows yang sudah ada.
        check("awal".equals(text()), "awal");

        set(ClipData.newPlainText("label", "halo"));
        check("halo".equals(text()), "halo");
        check("label".equals(get().getDescription().getLabel()), "label");

        // Bukan teks: tinggal di proses ini, Windows tidak diubah.
        set(ClipData.newRawUri("uri", Uri.parse("content://a/b")));
        check(get().getItemAt(0).getUri() != null, "uri");
        check(!(Boolean) call("hasClipboardText", null), "uri bukan teks");

        set(ClipData.newPlainText("", "LUAR"));
        check("dari windows".equals(text()), "dari windows");

        call("clearPrimaryClip", null);
        check(!(Boolean) call("hasPrimaryClip", null), "kosong");

        Class<?> type = Class.forName("android.content.IOnPrimaryClipChangedListener");
        Object listener = Proxy.newProxyInstance(
                type.getClassLoader(), new Class<?>[] {type}, new InvocationHandler() {
                    @Override
                    public Object invoke(Object proxy, Method method, Object[] arguments) {
                        if (method.getName().equals("equals")) {
                            return proxy == arguments[0];
                        }
                        changes++;
                        return null;
                    }
                });
        Method focused = services.getDeclaredMethod("clipboardFocused");
        focused.setAccessible(true);
        call("addPrimaryClipChangedListener", listener);
        set(ClipData.newPlainText("", "x"));
        check(changes == 1, "setelah set");
        set(ClipData.newPlainText("", "LUAR"));
        focused.invoke(null);
        check(changes == 3, "diubah di luar");
        focused.invoke(null);
        check(changes == 3, "tidak berubah");
        call("removePrimaryClipChangedListener", listener);
        set(ClipData.newPlainText("", "y"));
        check(changes == 3, "sudah dilepas");

        set(ClipData.newPlainText("", "BUTA"));
        check(get() == null, "ditolak");
    }

    private static void set(ClipData clip) throws Exception {
        call("setPrimaryClip", clip);
    }

    private static ClipData get() throws Exception {
        return (ClipData) call("getPrimaryClip", null);
    }

    private static String text() throws Exception {
        ClipData clip = get();
        return clip == null ? null : clip.getItemAt(0).getText().toString();
    }

    /** Argumen pertama {@code first}, sisanya (paket, user, perangkat) kosong. */
    private static Object call(String name, Object first) throws Exception {
        for (Method method : Class.forName("android.content.IClipboard").getMethods()) {
            if (!method.getName().equals(name)) {
                continue;
            }
            Class<?>[] types = method.getParameterTypes();
            Object[] arguments = new Object[types.length];
            for (int i = 0; i < types.length; i++) {
                arguments[i] = types[i] == int.class ? (Object) 0 : null;
            }
            if (first != null) {
                arguments[0] = first;
            }
            return method.invoke(service, arguments);
        }
        throw new NoSuchMethodException(name);
    }

    private static void check(boolean ok, String what) {
        if (!ok) {
            throw new AssertionError(what);
        }
    }
}
