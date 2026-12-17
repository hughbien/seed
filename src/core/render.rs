use std::path::Path;

use minijinja::{
    AutoEscape, Environment, Error, UndefinedBehavior, Value, context, syntax::SyntaxConfig,
    value::Serde,
};

use crate::{ProjectPlan, TemplateVars};

/// The in-memory rendering environment shared by all templates in a project.
pub struct TemplateContext {
    env: Environment<'static>,
    values: Value,
}

impl TemplateContext {
    pub fn new(plan: &ProjectPlan, vars: &TemplateVars) -> Result<Self, Error> {
        Self::with_git(plan, vars, None)
    }

    /// Expose only the selected profile name. Without Git, the key is defined and null.
    pub fn with_git(
        plan: &ProjectPlan,
        vars: &TemplateVars,
        profile_name: Option<&str>,
    ) -> Result<Self, Error> {
        let mut env = Environment::new();
        // Include the missing expression in errors even in release builds.
        env.set_debug(true);
        env.set_undefined_behavior(UndefinedBehavior::Strict);
        env.set_auto_escape_callback(|_| AutoEscape::None);
        env.set_syntax(
            SyntaxConfig::builder()
                .keep_trailing_newline(true)
                .build()?,
        );
        let values = context! {
            project => plan.project_name().as_str(),
            template => plan.template_name().as_str(),
            git => profile_name,
            vars => Serde(vars.as_map()),
        };
        Ok(Self { env, values })
    }

    /// Render UTF-8 source once. The relative path only identifies the template in errors.
    pub fn render(&self, name: &Path, source: &str) -> Result<String, Error> {
        self.env
            .render_named_str(&name.to_string_lossy(), source, self.values.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use minijinja::ErrorKind;

    fn context(args: &[&str]) -> TemplateContext {
        let plan =
            ProjectPlan::try_new("cli".parse().unwrap(), "A&B".parse().unwrap(), vec![]).unwrap();
        TemplateContext::new(&plan, &TemplateVars::parse(args).unwrap()).unwrap()
    }

    #[test]
    fn renders_plain_text_and_preserves_final_newlines() {
        let ctx = context(&[]);
        let name = Path::new("index.html.j2");
        let text = "{{ project }} from {{ template }}";
        assert_eq!(ctx.render(name, text).unwrap(), "A&B from cli");
        assert_eq!(
            ctx.render(name, &format!("{text}\n")).unwrap(),
            "A&B from cli\n"
        );
    }

    #[test]
    fn missing_values_require_an_explicit_fallback() {
        let ctx = context(&[]);
        let name = Path::new("docs/info.j2");
        let err = ctx.render(name, "Title\n{{ vars.license }}").unwrap_err();
        assert_eq!(err.kind(), ErrorKind::UndefinedError);
        assert_eq!(err.name(), Some("docs/info.j2"));
        assert_eq!(err.line(), Some(2));
        assert_eq!(
            ctx.render(name, r#"{{ vars.license | default("MIT") }}"#)
                .unwrap(),
            "MIT"
        );
    }

    #[test]
    fn supplied_strings_are_literal_and_cannot_replace_builtins() {
        let ctx = context(&["project=demo", "template={{ project }}"]);
        let source = "{{ project }} {{ template }} {{ vars.project }} {{ vars.template }}";
        assert_eq!(
            ctx.render(Path::new("file.j2"), source).unwrap(),
            "A&B cli demo {{ project }}"
        );
    }

    #[test]
    fn git_is_null_or_the_resolved_name_and_separate_from_user_data() {
        let plan =
            ProjectPlan::try_new("cli".parse().unwrap(), "app".parse().unwrap(), vec![]).unwrap();
        let vars = TemplateVars::parse(["git=other"]).unwrap();
        let source = r#"{% if git is defined and git is none %}off{% else %}{{ git }}{% endif %}|{{ git or "" }}|{{ vars.git }}"#;
        for (profile, expected) in [
            (None, "off||other"),
            (Some("private"), "private|private|other"),
        ] {
            let ctx = TemplateContext::with_git(&plan, &vars, profile).unwrap();
            assert_eq!(ctx.render(Path::new("info.j2"), source).unwrap(), expected);
        }
    }

    #[test]
    fn json_types_survive_rendering() {
        let ctx = context(&[
            "text=false",
            "flag:=false",
            "owner:=null",
            r#"db:={"ports":[80,443]}"#,
        ]);
        let source = concat!(
            "{% if vars.text %}text{% endif %}",
            "{% if vars.flag %}flag{% endif %}",
            "{% if vars.owner is defined and vars.owner is none %} null{% endif %}",
            "{% for port in vars.db.ports %} {{ port + 1 }}{% endfor %}",
        );
        assert_eq!(
            ctx.render(Path::new("file.j2"), source).unwrap(),
            "text null 81 444"
        );
    }
}
