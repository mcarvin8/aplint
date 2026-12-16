class Service {
    public static void lookup(Integer id) {}
    public static void lookup(String id) {} // expect: AL310
    public void save(List<String> names) {}
    public void save(Set<String> names) {} // expect: AL310
    public void save(String name) {}
    public void save(SObject record) {}
    public void save(Integer value) {} // expect: AL310
    public void describe(Schema.SObjectType token) {}
    public void describe(String name) {} // expect: AL310
    public void selectFields(List<SObjectField> tokens) {}
    public void selectFields(List<String> names) {} // expect: AL310
    public void run() {}
    public void stale() {} // expect: AL310
}
class Factory {
    public static Service build() { return new Service(); }
}
class Caller {
    List<Schema.SObjectField> fields() { return new List<Schema.SObjectField>(); }
    void invoke(Integer input) {
        Service.lookup(input);
        Factory.build().run();
        Factory.build().selectFields(fields());
        Factory.build().save(new List<String>{'a'});
        Factory.build().save(new String[]{'b'});
        Factory.build().save(new Account());
        Factory.build().save('a');
        Factory.build().describe(Account.SObjectType);
        unknownFactory().stale();
    }
}
class Client { void start() { new Caller().invoke(1); } }
