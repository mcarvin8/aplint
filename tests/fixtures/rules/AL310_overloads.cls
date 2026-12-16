class Service {
    public static void lookup(Integer id) {}
    public static void lookup(String id) {} // expect: AL310
    public void run() {}
    public void stale() {} // expect: AL310
}
class Factory {
    public static Service build() { return new Service(); }
}
class Caller {
    void invoke(Integer input) {
        Service.lookup(input);
        Factory.build().run();
        unknownFactory().stale();
    }
}
