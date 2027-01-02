class Describes {
    void lookup(){Schema.getGlobalDescribe();}
    void run(Boolean flag){
        if(flag){lookup();}else{System.Schema.describeSObjects(null);}
        Schema.describeSObjects(null); // expect: GE003
    }
    void separate(Boolean flag){
        if(flag){lookup();return;}
        lookup();
    }
    void repeating(){while(true){lookup();}} // expect: GE003
    void twice(){
        Schema.getGlobalDescribe();
        this.lookup(); // expect: GE003
    }
    void cheap(){Schema.getGlobalDescribe();Schema.describeDataCategoryGroups(null);}
    void unrelated(){Schema.sObjectType.Account.getDescribe();lookup();}
    void early(Boolean flag){
        if(flag){lookup();throw new IllegalArgumentException();}else{return;}
        lookup();
    }
    void right(Boolean flag){
        if(flag){}else{lookup();}
        lookup(); // expect: GE003
    }
    void left(Boolean flag){
        if(flag){lookup();}
        lookup(); // expect: GE003
    }
    void exclusive(Boolean flag){
        if(flag){lookup();}else{lookup();}
    }
}
