package java.lang;

public final class Class<T> {
    private transient int accessFlags;
    private transient ClassLoader classLoader;
    private transient Class<?> componentType;
    private transient Object[] ifTable;
    private transient String name;
    private transient int primitiveType;
    private transient Class<? super T> superClass;

    private Class() {}

    public Class<?> getComponentType() {
        return componentType;
    }

    public Class<? super T> getSuperclass() {
        return isInterface() ? null : superClass;
    }

    public native String getName();

    /** shortcut: dari nama, jadi kelas anonim dan lokal tidak seperti JDK. */
    public String getSimpleName() {
        if (componentType != null) {
            return componentType.getSimpleName() + "[]";
        }
        String name = getName();
        return name.substring(Math.max(name.lastIndexOf('.'), name.lastIndexOf('$')) + 1);
    }

    public native boolean isInterface();

    public native boolean isInstance(Object object);

    public native boolean isAssignableFrom(Class<?> other);

    public boolean desiredAssertionStatus() {
        return false;
    }

    public String toString() {
        String kind = isInterface() ? "interface " : "class ";
        return isPrimitiveName() ? getName() : kind + getName();
    }

    private boolean isPrimitiveName() {
        String name = getName();
        return name.equals("int") || name.equals("long") || name.equals("char") || name.equals("byte")
                || name.equals("short") || name.equals("float") || name.equals("double")
                || name.equals("boolean") || name.equals("void");
    }
}
