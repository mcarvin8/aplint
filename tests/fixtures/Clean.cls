/**
 * A class that follows every aplint rule.
 */
public with sharing class Clean {
    private static final Integer MAX_RETRIES = 3;

    /**
     * Updates the accounts and their contacts.
     * @param accs the accounts
     */
    public static void bulk(List<Account> accs) {
        List<Contact> cs = [SELECT Id FROM Contact WHERE AccountId IN :accs WITH USER_MODE];
        for (Account a : accs) {
            a.Name = a.Name.trim();
        }
        update as user accs;
        update as user cs;
        try {
            doWork();
        } catch (Exception e) {
            Logger.error(e);
        }
        // aplint-disable-next-line AL502,AL107
        System.debug('allowed');
    }

    private static void doWork() {
        Schema.DescribeSObjectResult d = Account.SObjectType.getDescribe(SObjectDescribeOptions.DEFERRED);
        Logger.info(d.getName());
    }
}
