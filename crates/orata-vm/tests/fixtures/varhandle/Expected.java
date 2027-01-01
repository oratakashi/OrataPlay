import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.util.Map;
import java.util.TreeMap;

/** Menjalankan setiap kasus di JVM. Tidak ikut masuk ke DEX. */
public class Expected {
    public static void main(String[] args) throws Exception {
        Map<String, Long> results = new TreeMap<>();
        for (Method method : demo.Handles.class.getDeclaredMethods()) {
            if (Modifier.isPublic(method.getModifiers()) && method.getReturnType() == long.class) {
                results.put(method.getName(), (Long) method.invoke(null));
            }
        }
        results.forEach((name, value) -> System.out.println(name + "=" + value));
        // Thread daemon yang masih berputar tidak menahan JVM.
    }
}
