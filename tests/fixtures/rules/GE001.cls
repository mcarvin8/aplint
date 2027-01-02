public interface Orphan {} // expect: GE001
public abstract class NeverExtended {} // expect: GE001
global interface ExtensionPoint {}
global abstract class PublicApi {}
public interface Parent {}
public interface Child extends Parent {}
public abstract class Base implements Child {}
public class Concrete extends Base {}
public class Outer { public interface Nested {} }
@isTest public abstract class TestBase {}
public interface Repeated {}
public interface REPEATED {}
