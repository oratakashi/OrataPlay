package orata;

import java.lang.reflect.Array;

/** Membuat object anotasi dari nilai yang dibaca VM dari DEX (P2-07). */
final class Annotations {
    private Annotations() {}

    static Object create(Class<?> type, String[] names, Object[] values)
            throws ReflectiveOperationException {
        Class<?> member = Class.forName("libcore.reflect.AnnotationMember");
        Object members = Array.newInstance(member, names.length);
        for (int i = 0; i < names.length; i++) {
            Array.set(members, i, member.getConstructor(String.class, Object.class)
                    .newInstance(names[i], values[i]));
        }
        return Class.forName("libcore.reflect.AnnotationFactory")
                .getMethod("createAnnotation", Class.class, members.getClass())
                .invoke(null, type, members);
    }
}
