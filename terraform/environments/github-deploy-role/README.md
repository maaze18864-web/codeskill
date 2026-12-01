# GitHub Actions deployment role policy

This small Terraform stack adds the Systems Manager permissions required for the production workflow to update the standalone frontend and backend EC2 instances. It does not create or replace the role, change its OIDC trust, modify ECR permissions, or touch application, database, or networking resources.

The AWS provider is restricted to account `772759382177`. Run it with an AWS identity that can update the inline policy on `codeskill-prod-github-deploy`:

```sh
terraform init
terraform plan
terraform apply
```

Review the plan before applying. The policy permits `ssm:SendCommand` only for the `AWS-RunShellScript` document and the two configured EC2 instances; `ssm:GetCommandInvocation` requires `Resource: "*"` for command polling.
