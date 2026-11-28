use std::collections::BTreeSet;

use k8s_openapi::api::networking::v1::Ingress;
use kube::{Api, Client, ResourceExt, api::ListParams};

pub async fn preview_urls(client: Client, namespace: &str) -> Result<Vec<String>, kube::Error> {
    let ingresses: Api<Ingress> = Api::namespaced(client, namespace);
    let list = ingresses.list(&ListParams::default()).await?;
    Ok(urls(&list.items, namespace))
}

fn urls(ingresses: &[Ingress], namespace: &str) -> Vec<String> {
    let mut urls = BTreeSet::new();
    for ingress in ingresses {
        let annotations = ingress.annotations();
        if ingress.metadata.deletion_timestamp.is_some()
            || annotations
                .get("meta.helm.sh/release-name")
                .is_none_or(|v| v != "evanescent")
            || annotations
                .get("meta.helm.sh/release-namespace")
                .is_none_or(|v| v != namespace)
        {
            continue;
        }
        let Some(spec) = &ingress.spec else { continue };
        for rule in spec.rules.iter().flatten() {
            let Some(host) = rule.host.as_deref().filter(|host| valid_host(host)) else {
                continue;
            };
            let tls = spec
                .tls
                .iter()
                .flatten()
                .any(|tls| tls.hosts.iter().flatten().any(|entry| entry == host));
            let scheme = if tls { "https" } else { "http" };
            for path in rule.http.iter().flat_map(|http| &http.paths) {
                let Some(value) = path.path.as_deref().filter(|path| valid_path(path)) else {
                    continue;
                };
                if matches!(path.path_type.as_str(), "Exact" | "Prefix") {
                    urls.insert(format!("{scheme}://{host}{value}"));
                }
            }
        }
    }
    urls.into_iter().collect()
}

fn valid_host(host: &str) -> bool {
    host.split('.').all(|label| {
        !label.is_empty()
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

fn valid_path(path: &str) -> bool {
    path.starts_with('/')
        && path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/-._~".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::{Ingress, urls};
    use serde_json::json;

    #[test]
    fn only_reports_explicit_paths_on_the_managed_release() {
        let sample = json!({
            "metadata": {"annotations": {
                "meta.helm.sh/release-name": "evanescent",
                "meta.helm.sh/release-namespace": "demo"
            }},
            "spec": {
                "tls": [{"hosts":["demo.example.com"]}],
                "rules": [{"host":"demo.example.com","http":{"paths":[
                    {"path":"/app","pathType":"Prefix","backend":{"service":{"name":"web","port":{"number":80}}}},
                    {"path":"/app","pathType":"Exact","backend":{"service":{"name":"web","port":{"number":80}}}},
                    {"path":"/.*","pathType":"ImplementationSpecific","backend":{"service":{"name":"web","port":{"number":80}}}}
                ]}}]
            }
        });
        let ingress: Ingress = serde_json::from_value(sample).unwrap();
        assert!(urls(std::slice::from_ref(&ingress), "other").is_empty());
        assert_eq!(urls(&[ingress], "demo"), ["https://demo.example.com/app"]);
    }
}
