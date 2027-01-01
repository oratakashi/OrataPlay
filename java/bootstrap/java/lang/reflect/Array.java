package java.lang.reflect;

public final class Array {
    private Array() {}

    private static native Object create(Class<?> component, int length);

    public static Object newInstance(Class<?> component, int length) {
        return create(component, length);
    }

    /** Array multidimensi, yang juga dipakai `d8` untuk `new int[a][b]`. */
    public static Object newInstance(Class<?> component, int... lengths) {
        return nest(component, lengths, 0);
    }

    private static Object nest(Class<?> component, int[] lengths, int depth) {
        Class<?> element = component;
        for (int i = depth + 1; i < lengths.length; i++) {
            element = create(element, 0).getClass();
        }
        Object array = create(element, lengths[depth]);
        if (depth + 1 < lengths.length) {
            Object[] outer = (Object[]) array;
            for (int i = 0; i < outer.length; i++) {
                outer[i] = nest(component, lengths, depth + 1);
            }
        }
        return array;
    }
}
