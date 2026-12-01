terraform {
  required_version = ">= 1.5.0"
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }
}

provider "aws" {
  region              = var.aws_region
  allowed_account_ids = [var.aws_account_id]
}

# Add only the SSM permissions required by deploy.yml. The existing role trust,
# ECR permissions, and other inline policies remain managed separately.
resource "aws_iam_role_policy" "standalone_instance_deployment" {
  name = "CodeSkillStandaloneInstanceDeployment"
  role = var.github_deploy_role_name

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Sid    = "SendRunShellScriptToCodeSkillInstances"
        Effect = "Allow"
        Action = ["ssm:SendCommand"]
        Resource = [
          "arn:aws:ssm:${var.aws_region}::document/AWS-RunShellScript",
          "arn:aws:ec2:${var.aws_region}:${var.aws_account_id}:instance/${var.frontend_instance_id}",
          "arn:aws:ec2:${var.aws_region}:${var.aws_account_id}:instance/${var.backend_instance_id}"
        ]
      },
      {
        Sid      = "ReadDeploymentCommandStatus"
        Effect   = "Allow"
        Action   = ["ssm:GetCommandInvocation"]
        Resource = "*"
      }
    ]
  })
}
