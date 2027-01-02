public interface Orphan {} // expect: GE001
public abstract class NeverExtended {} // expect: GE001
global interface ExtensionPoint {}
global abstract class PublicApi {}
public interface Parent {}
public interface Child extends Parent {}
public abstract class Base implements Child {}
public class Concrete extends Base {}
public class Outer {
    public interface Nested {} // expect: GE001
    public interface Contract {}
    public abstract class BaseInner {}
    public class Local extends BaseInner implements Contract {}
}
public interface Contract {} // expect: GE001
public class Second {
    public interface Nested {}
    public interface Contract {} // expect: GE001
}
public class External implements Second.Nested {}
@isTest public class Factory {
    public interface Defaults {} // expect: GE001
}
public class Third {
    public interface Local extends Second.Nested {} // expect: GE001
}
@isTest public abstract class TestBase {}
public interface Repeated {}
public interface REPEATED {}
public interface Incomplete { void missing(; }\n