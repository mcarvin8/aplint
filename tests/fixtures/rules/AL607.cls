public class AL607 {
    Account acc;
    Database.DMLOptions opts;

    void dml(List<Account> accs) {
        insert accs; // expect: AL607
        insert as user accs;
        Database.insert(accs, AccessLevel.USER_MODE);
        Database.insert(accs, System.AccessLevel.SYSTEM_MODE);
        upsert new Account(); // expect: AL607, AL607
        insert new Account[]{ new Account(Name = 'x') }; // expect: AL607
        insert new List<Account>{ new Account(Name = 'x'), new Contact() }; // expect: AL607, AL607
        insert new List<Account>();
        Database.insert(new List<Account>(), opts); // expect: AL607
        for (Account a : accs) { update a; } // expect: AL607
        try { delete acc; } catch (DmlException e) { insert e; } // expect: AL607
    }

    void checked(Account a, Lead l, Contact c) {
        if (Schema.sObjectType.Account.isUpdateable()) {}
        update a;
        insert a; // expect: AL607
        if (!Lead.SObjectType.getDescribe().isDeletable()) { return; }
        delete l;
        if (!Contact.getSObjectType().getDescribe().isCreateable()) { return; }
        insert c;
    }

    void caseSensitive(Contact c) {
        if (Schema.SObjectType.Contact.isUpdateable()) {}
        update c; // expect: AL607
    }

    void notVisited(Opportunity o) {
        // A check in a declaration's initializer is not seen.
        Boolean ok = Schema.sObjectType.Opportunity.isDeletable();
        delete o; // expect: AL607
    }

    void queries() {
        // Any check on the type (here isUpdateable above) satisfies a query.
        List<Account> a = [SELECT Id FROM Account];
        List<Account> b = [SELECT Id FROM Account WITH USER_MODE];
        List<Account> c = [SELECT Id FROM Account WITH SECURITY_ENFORCED];
        List<Case> d = [SELECT Id, (SELECT Id FROM CaseComments) FROM Case]; // expect: AL607, AL607
        for (Lead l : [SELECT Id FROM Lead]) {}
        for (Task tk : [SELECT Id FROM Task]) {} // expect: AL607
        if ([SELECT COUNT() FROM Task] > 0) {}
    }

    List<Account> allowed() {
        if (!Schema.sObjectType.Account.isAccessible()) { return null; }
        return [SELECT Id FROM Account];
    }

    public Integer count { get { return [SELECT COUNT() FROM Account]; } }

    @IsTest
    static void inTest() { insert new Account(); }
}
