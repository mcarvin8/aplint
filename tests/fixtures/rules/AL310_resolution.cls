class Action {
    public void execute(Options.Mode mode) {}
    public void execute(String mode) {} // expect: AL310
    public void log(Exception error) {}
    public void log(String message) {} // expect: AL310
    public void orderBy(Schema.SObjectField field) {}
    public void orderBy(String name) {} // expect: AL310
    public void load(List<SObject> records) {}
    public void load(Set<SObject> records) {} // expect: AL310
    public void selectKey(Id key) {}
    public void selectKey(String key) {} // expect: AL310
}
class FirstBuilder {
    public FirstBuilder configure() { return this; }
    public FirstBuilder prepare() { return this; }
    public FirstBuilder finish() { return this; }
    public void save() {}
}
class OtherBuilder {
    public OtherBuilder configure() { return this; }
    public OtherBuilder prepare() { return this; } // expect: AL310
    public OtherBuilder finish() { return this; } // expect: AL310
    public void save() {} // expect: AL310
}
class Caller {
    void run(Action action, Options config, Account acct, ApexPages.StandardSetController controller) {
        action.execute(Options.Mode.FAST);
        action.log(new AuraHandledException('bad input'));
        action.orderBy(Contact.Name);
        action.load(acct.Contacts);
        action.load(new List<Contact>());
        action.load(controller.getSelected());
        action.selectKey(config.key);
        new FirstBuilder().configure().prepare().finish().save();
        new OtherBuilder().configure();
    }
}
class Options {
    public Id key;
    public enum Mode { FAST, SAFE }
}
class LocalCalls {
    public void start() { helper(); } // expect: AL310
    private void helper() {}
}
