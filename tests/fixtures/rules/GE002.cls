class Operations {
    void run(List<Account> rows){
        for(Account row : rows){
            save(row); // expect: GE002
            Database.setSavepoint();
            Database.update(row); // expect: GE002
            List<Account> xs = [SELECT Id FROM Account]; // expect: GE002
            Database.query('SELECT Id FROM Account'); // expect: GE002
            insert row; // expect: GE002
            this.recur(row); // expect: GE002
            ambiguous(row);
            outside();
            Other.save(row);
            Schema.getGlobalDescribe();
        }
        for(Account row : [SELECT Id FROM Account]) {}
        for(Account r : rows){save(r);} // expect: GE002
        for(Integer i = Database.countQuery('SELECT count() FROM Account'); i > 0; i--) {}
        while(true){
            guarded(true); // expect: GE002
            impossible(true);
        }
        update rows;
        save(rows[0]);
    }
    void guarded(Boolean flag){if(flag){return;} insert new Account();}
    void impossible(Boolean flag){if(flag){return;}else{return;} insert new Account();}
    void parameters(Operations helper,Account row){
        for(Integer i=0;i<3;i++){ HELPER.save(row); } // expect: GE002
    }
    void locals(Account row){
        if(row!=null){
            Operations writer=new Operations();
            while(true){writer.save(row);} // expect: GE002
        }else{
            Other writer=new Other();
            while(true){writer.save(row);}
        }
    }
    void save(Account row){update row;}
    void recur(Account row){recur(row); save(row);}
    void outside(){outside();}
    void ambiguous(Account row){update row;}
    void ambiguous(Contact row){}
    @isTest static void example(){while(true){insert new Account();}}
}
class Other { void save(Account a){} }
@isTest class TestOperations { void testRun(){while(true){delete new Account();}} }
