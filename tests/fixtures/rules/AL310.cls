public class Service {
    public void run() { helper(); }
    private void helper() {}
    private void helper(Integer x) {} // expect: AL310
    public void stale() {} // expect: AL310
    @AuraEnabled public static void endpoint() {}
}
class Caller {
    void invoke(Service s) { s.RUN(); }
}
class Untouched {
    void ignored() {}
}
