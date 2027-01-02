import java.lang.reflect.InvocationHandler;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.util.Arrays;

/** `java.lang.reflect.Proxy` di atas `core-oj`. */
public class Proxies {
    interface Calculator {
        int add(int a, int b);

        long twice(long value);

        String join(String left, char middle, double right);

        void touch(int[] values);

        boolean missing();

        void fails() throws Exception;
    }

    public static void main(String[] args) throws Exception {
        InvocationHandler handler = new InvocationHandler() {
            @Override
            public Object invoke(Object proxy, Method method, Object[] arguments) throws Throwable {
                switch (method.getName()) {
                    case "add":
                        return (Integer) arguments[0] + (Integer) arguments[1];
                    case "twice":
                        return (Long) arguments[0] * 2;
                    case "join":
                        return "" + arguments[0] + arguments[1] + arguments[2];
                    case "touch":
                        ((int[]) arguments[0])[0] = 7;
                        return null;
                    case "fails":
                        throw new Exception("gagal");
                    case "toString":
                        return "kalkulator";
                    case "hashCode":
                        return 42;
                    case "run":
                        System.out.println("run " + (arguments == null));
                        return null;
                    default:
                        return null;
                }
            }
        };
        Calculator proxy = (Calculator) Proxy.newProxyInstance(Proxies.class.getClassLoader(),
                new Class<?>[] {Calculator.class, Runnable.class}, handler);

        System.out.println(proxy.add(2, 3));
        System.out.println(proxy.twice(1L << 40));
        System.out.println(proxy.join("a", 'b', 1.5));
        int[] values = new int[1];
        proxy.touch(values);
        System.out.println(Arrays.toString(values));
        ((Runnable) proxy).run();
        System.out.println(proxy + " " + proxy.hashCode());
        try {
            proxy.missing();
        } catch (NullPointerException e) {
            System.out.println("hasil null untuk boolean");
        }
        try {
            proxy.fails();
        } catch (Exception e) {
            System.out.println(e.getMessage());
        }
        System.out.println(Proxy.isProxyClass(proxy.getClass()) + " "
                + (Proxy.getInvocationHandler(proxy) == handler));
        Object again = Proxy.newProxyInstance(Proxies.class.getClassLoader(),
                new Class<?>[] {Calculator.class, Runnable.class}, handler);
        System.out.println(again.getClass() == proxy.getClass());

        // Stack trace dibaca sebagai objek, bukan hanya ditulis VM.
        StackTraceElement top = new RuntimeException().getStackTrace()[0];
        System.out.println(top.getClassName() + "." + top.getMethodName() + " "
                + top.getFileName() + " " + (top.getLineNumber() > 0));
    }
}
