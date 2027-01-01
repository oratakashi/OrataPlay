package fixture;

import java.lang.invoke.MethodHandle;
import java.lang.invoke.MethodHandles;
import java.lang.invoke.MethodType;
import java.lang.invoke.VarHandle;
import java.util.function.IntSupplier;

public class Handles {
    private volatile int value;
    private static final VarHandle VALUE;

    static {
        try {
            VALUE = MethodHandles.lookup().findVarHandle(Handles.class, "value", int.class);
        } catch (ReflectiveOperationException e) {
            throw new ExceptionInInitializerError(e);
        }
    }

    interface Named { default String name() { return "bawaan"; } static Named of() { return new Named() {}; } }

    boolean swap(int from, int to) { return VALUE.compareAndSet(this, from, to); }

    int call(MethodHandle handle, long wide) throws Throwable { return (int) handle.invokeExact(this, wide, "teks"); }

    MethodHandle find() throws Exception {
        return MethodHandles.lookup().findVirtual(Handles.class, "call", MethodType.methodType(int.class, long.class));
    }

    IntSupplier supplier(int extra) { return () -> value + extra; }

    static int spin(int n) { outer: for (;;) { for (int i = 0; ; i++) { if (i == n) break outer; if (i > 9) continue outer; } } return n; }
}
