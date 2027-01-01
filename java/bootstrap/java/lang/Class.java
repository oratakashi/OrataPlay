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
}
