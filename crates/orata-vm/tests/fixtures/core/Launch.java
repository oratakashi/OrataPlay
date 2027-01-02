/**
 * Proses aplikasi dari {@code ActivityThread} sampai activity di {@code onResume} (P2-07).
 * Yang mencetak adalah kelas di {@code app.apk}, yang juga mengakhiri proses.
 */
public class Launch {
    public static void main(String[] args) throws Exception {
        Class.forName("orata.AppMain", true, Launch.class.getClassLoader())
                .getMethod("main", String[].class)
                .invoke(null, (Object) new String[0]);
    }
}
