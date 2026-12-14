public class AL607_order {
    void before() {
        // Fields are mapped before any method body is visited.
        accs = [SELECT Id FROM Account]; // expect: AL607
    }

    void topLevel() {
        // A check in a method called after the DML still counts (PMD quirk).
        insert acc;
        check();
    }

    void viaHelper() {
        check();
        insert acc;
    }

    void check() { Schema.sObjectType.Account.isCreateable(); }

    List<Account> accs;
    Account acc;
}
