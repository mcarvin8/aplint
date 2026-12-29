class Panel {
    render() {
        this.template.children; // expect: LW016
        this.template.childNodes[0]; // expect: LW016
        this.template?.firstChild; // expect: LW016
        this.template[firstElementChild]; // expect: LW016
        this.template.lastChild; // expect: LW016
        this.template.lastElementChild; // expect: LW016
        const { safe, firstChild: a, lastChild: b } = this.template; // expect: LW016
        const { template: { childNodes: nodes } } = this; // expect: LW016
        const { [children]: list } = this.template; // expect: LW016
        const { template: { root }, other: { children: x } } = this;
        const { children: other } = another.template;
        const { template } = this;
        this.template['firstChild'];
        this['template'].children;
        this.template.querySelector('div').children;
        this.template.host;
        this.other.children;
        other.template.children;
    }
}
