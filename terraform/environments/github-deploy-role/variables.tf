variable "aws_account_id" {
  description = "AWS account containing the production CodeSkill instances"
  type        = string
  default     = "772759382177"
}

variable "aws_region" {
  description = "AWS region containing the production CodeSkill instances"
  type        = string
  default     = "ap-south-1"
}

variable "github_deploy_role_name" {
  description = "Existing GitHub Actions OIDC deployment role to add the SSM policy to"
  type        = string
  default     = "codeskill-prod-github-deploy"
}

variable "frontend_instance_id" {
  description = "Standalone production frontend EC2 instance"
  type        = string
  default     = "i-04071052cabc1dbf5"
}

variable "backend_instance_id" {
  description = "Standalone production backend EC2 instance"
  type        = string
  default     = "i-039cbb19ddcd23345"
}
