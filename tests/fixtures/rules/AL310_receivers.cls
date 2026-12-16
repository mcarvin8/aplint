class Job {
    void fromMap() {}
    void fromCast() {}
    void fromArray() {}
    void neverCalled() {} // expect: AL310
}
class Client {
    Map<Id, List<Job>> jobs;
    public void run(Id key, Object value) {
        jobs.get(key).get(0).fromMap();
        ((Job)value).fromCast();
        jobs.get(key)[0].fromArray();
    }
    private static void helper() {}
    class Inner {
        void go() { helper(); }
    }
}
interface Contract { void invoke(); }
abstract class Middle implements Contract {}
class Leaf extends Middle {
    public void invoke() {}
    public void unused() {} // expect: AL310
}
class Driver {
    void start(Contract c, Client client) { c.invoke(); client.run(null, null); }
}
