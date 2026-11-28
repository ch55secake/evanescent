use std::{collections::BTreeMap, env};

use k8s_openapi::{
    api::networking::v1::{
        NetworkPolicy, NetworkPolicyEgressRule, NetworkPolicyIngressRule, NetworkPolicyPeer,
        NetworkPolicyPort, NetworkPolicySpec,
    },
    apimachinery::pkg::{apis::meta::v1::LabelSelector, util::intstr::IntOrString},
};
use kube::{
    Api, Client,
    api::{ObjectMeta, PostParams},
};

const NAME: &str = "evanescent-isolation";
const INGRESS_LABEL: &str = "evanescent.caelurium.github.io/preview-ingress";

pub fn enabled_from_env() -> Result<bool, std::io::Error> {
    match env::var("EVANESCENT_NETWORK_ISOLATION") {
        Ok(value) if value == "true" => Ok(true),
        Ok(value) if value == "false" => Ok(false),
        Err(env::VarError::NotPresent) => Ok(false),
        _ => Err(std::io::Error::other(
            "EVANESCENT_NETWORK_ISOLATION must be true or false",
        )),
    }
}

pub async fn ensure(client: Client, namespace: &str) -> Result<(), kube::Error> {
    let policies: Api<NetworkPolicy> = Api::namespaced(client, namespace);
    if policies.get_opt(NAME).await?.is_none() {
        policies.create(&PostParams::default(), &policy()).await?;
    }
    Ok(())
}

fn policy() -> NetworkPolicy {
    let same_namespace = NetworkPolicyPeer {
        pod_selector: Some(LabelSelector::default()),
        ..NetworkPolicyPeer::default()
    };
    let ingress = NetworkPolicyPeer {
        namespace_selector: Some(selector(INGRESS_LABEL, "true")),
        ..NetworkPolicyPeer::default()
    };
    let dns = NetworkPolicyPeer {
        namespace_selector: Some(selector("kubernetes.io/metadata.name", "kube-system")),
        pod_selector: Some(selector("k8s-app", "kube-dns")),
        ..NetworkPolicyPeer::default()
    };
    NetworkPolicy {
        metadata: ObjectMeta {
            name: Some(NAME.into()),
            ..ObjectMeta::default()
        },
        spec: Some(NetworkPolicySpec {
            pod_selector: Some(LabelSelector::default()),
            policy_types: Some(vec!["Ingress".into(), "Egress".into()]),
            ingress: Some(vec![NetworkPolicyIngressRule {
                from: Some(vec![same_namespace.clone(), ingress]),
                ..NetworkPolicyIngressRule::default()
            }]),
            egress: Some(vec![
                NetworkPolicyEgressRule {
                    to: Some(vec![same_namespace]),
                    ..NetworkPolicyEgressRule::default()
                },
                NetworkPolicyEgressRule {
                    to: Some(vec![dns]),
                    ports: Some(
                        ["UDP", "TCP"]
                            .map(|protocol| NetworkPolicyPort {
                                protocol: Some(protocol.into()),
                                port: Some(IntOrString::Int(53)),
                                ..NetworkPolicyPort::default()
                            })
                            .into(),
                    ),
                },
            ]),
        }),
    }
}

fn selector(key: &str, value: &str) -> LabelSelector {
    LabelSelector {
        match_labels: Some(BTreeMap::from([(key.into(), value.into())])),
        ..LabelSelector::default()
    }
}

#[cfg(test)]
mod tests {
    use super::{LabelSelector, policy};

    #[test]
    fn isolates_all_pods_and_opens_only_explicit_peers() {
        let spec = policy().spec.unwrap();
        assert_eq!(spec.pod_selector, Some(LabelSelector::default()));
        assert_eq!(spec.policy_types.unwrap(), ["Ingress", "Egress"]);
        let egress = spec.egress.unwrap();
        assert_eq!(egress.len(), 2);
        for rule in egress {
            for peer in rule.to.unwrap() {
                assert!(peer.ip_block.is_none());
                assert!(peer.pod_selector.is_some());
            }
        }
    }
}
