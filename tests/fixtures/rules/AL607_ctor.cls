public with sharing class AL607_ctor {
    public AL607_ctor() {
        if (!Schema.sObjectType.Contact.isCreateable()) { throw new SecurityException(); }
    }
    void m(Contact c, Lead l) {
        insert c;
        insert l; // expect: AL607
    }
    public class SecurityException extends Exception {}
}
