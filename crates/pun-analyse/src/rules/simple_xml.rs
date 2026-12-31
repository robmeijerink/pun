use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::method::{MethodReturnTypeProvider, MethodTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{get_bool, get_string};

static META: ProviderMeta = ProviderMeta::new(
    "pun-simple-xml",
    "pun",
    "PHPStan's SimpleXMLElement::asXML() return type",
);

/// `asXML()`, and its alias `saveXML()`, tell whether they wrote the file they are given, or return the XML.
pub(super) struct SimpleXml;

impl Provider for SimpleXml {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl MethodReturnTypeProvider for SimpleXml {
    fn targets() -> &'static [MethodTarget] {
        static TARGETS: [MethodTarget; 2] = [
            MethodTarget::exact(b"SimpleXMLElement", b"asXML"),
            MethodTarget::exact(b"SimpleXMLElement", b"saveXML"),
        ];
        &TARGETS
    }

    fn get_return_type(
        &self,
        _: &ProviderContext<'_, '_, '_>,
        _: &[u8],
        _: &[u8],
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        if invocation.argument_count() == 1 {
            return Some(get_bool());
        }
        let mut xml = get_string();
        xml.types.to_mut().push(TAtomic::Scalar(TScalar::r#false()));
        Some(xml)
    }
}
