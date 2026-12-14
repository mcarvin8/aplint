public class AL607_nested {
    void nested() {
        // The search for earlier calls stops at the statement holding the DML.
        if (x) { insert acc; } // expect: AL607
        check();
    }

    void check() { Schema.sObjectType.Account.isCreateable(); }

    Account acc;
    Boolean x;
}
