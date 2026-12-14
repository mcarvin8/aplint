List<Account> loose = [SELECT Id FROM Account]; // expect: AL607
insert loose; // expect: AL607

static void m(Account a) {
    insert a; // expect: AL607
}
