package java.lang.invoke;

public class MethodHandles {
    public static native Lookup lookup();

    public static VarHandle arrayElementVarHandle(Class<?> arrayClass) {
        if (arrayClass.getComponentType() == null) {
            throw new IllegalArgumentException("bukan array");
        }
        return new ArrayElementVarHandle(arrayClass);
    }

    public static final class Lookup {
        private Class<?> lookupClass;

        private Lookup() {}

        public native VarHandle findVarHandle(Class<?> owner, String name, Class<?> type)
                throws NoSuchFieldException, IllegalAccessException;

        public native VarHandle findStaticVarHandle(Class<?> owner, String name, Class<?> type)
                throws NoSuchFieldException, IllegalAccessException;
    }
}
